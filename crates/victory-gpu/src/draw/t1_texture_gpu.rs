use super::*;
use crate::{descriptor, host as gpu};
use windows::Win32::Graphics::Dxgi::*;
use windows::core::{Interface, s};
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree,
};

const DESC: [u32; 14] = [3, 0, 0, 0, 4, 0, 4, 0x10001, 28, 1, 0, 1, 0, 0];
const STRIDE: usize = 65536;
const PIXELS: usize = 16;
const READ_BYTES: u64 = (PIXELS * 4) as u64;

struct Backing(*mut u8);

impl Backing {
    fn new() -> Self {
        // SAFETY: the allocation is private, and survives all fixture submissions.
        let at = unsafe {
            VirtualAlloc(
                std::ptr::null(),
                2 * STRIDE,
                MEM_RESERVE | MEM_COMMIT,
                PAGE_READWRITE,
            )
        };
        assert!(!at.is_null());
        assert!(crate::resource::placed_bytes(&DESC).unwrap() <= STRIDE as u64);
        Self(at.cast())
    }

    fn fill(&self, colors: [u32; 2]) {
        // Route the single range notification through the runtime's write path.
        let _write = crate::watch::kernel_writing(self.0 as usize, 2 * STRIDE);
        for (i, color) in colors.into_iter().enumerate() {
            // SAFETY: each texture has an independent aligned backing within the allocation.
            let words = unsafe {
                std::slice::from_raw_parts_mut(self.0.add(i * STRIDE).cast::<u32>(), STRIDE / 4)
            };
            words.fill(color);
        }
    }
}

impl Drop for Backing {
    fn drop(&mut self) {
        // SAFETY: engine submissions are settled before the fixture releases its allocation.
        unsafe { VirtualFree(self.0.cast(), 0, MEM_RELEASE) };
    }
}

#[test]
#[ignore = "requires app-local D3D12 debug layer and full GBV"]
fn t1_two_heaps_refresh_texture_pixels_and_keep_inflight_reads() {
    assert!(
        gpu::late(),
        "enable VICTORY_LATE_WAIT=1 for the in-flight case"
    );
    let host = gpu::host().expect("D3D12 device");
    descriptor::host::probe_view_limit();
    let _debug = host
        .device
        .cast::<ID3D12DebugDevice>()
        .expect("debug layer");
    let info = host.device.cast::<ID3D12InfoQueue>().expect("InfoQueue");
    // SAFETY: the queried device and process-local message queue stay alive.
    unsafe {
        let factory: IDXGIFactory4 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
        let adapter: IDXGIAdapter1 = factory
            .EnumAdapterByLuid(host.device.GetAdapterLuid())
            .unwrap();
        let desc = adapter.GetDesc1().unwrap();
        let software = desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0;
        assert_eq!(software, std::env::var_os("VICTORY_D3D12_WARP").is_some());
        eprintln!(
            "T1 adapter={} debug=active",
            String::from_utf16_lossy(&desc.Description).trim_end_matches('\0')
        );
        info.ClearStoredMessages();
    }

    let shader = gpu::compile(
        r#"
        #define ROOT "DescriptorTable(SRV(t0)), UAV(u0)"
        Texture2D<float4> source : register(t0);
        RWByteAddressBuffer result : register(u0);
        [RootSignature(ROOT)]
        [numthreads(4, 4, 1)]
        void main(uint3 id : SV_DispatchThreadID) {
            uint4 c = (uint4)round(saturate(source.Load(int3(id.xy, 0))) * 255.0);
            result.Store((id.y * 4 + id.x) * 4, c.x | (c.y << 8) | (c.z << 16) | (c.w << 24));
        }
        "#,
        s!("main"),
        s!("cs_5_1"),
    )
    .unwrap();
    // SAFETY: the shader bytecode and signature are live during pipeline creation.
    let (root, pso): (ID3D12RootSignature, ID3D12PipelineState) = unsafe {
        let root = host.device.CreateRootSignature(0, &shader).unwrap();
        let pso = host
            .device
            .CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&root),
                CS: D3D12_SHADER_BYTECODE {
                    pShaderBytecode: shader.as_ptr().cast(),
                    BytecodeLength: shader.len(),
                },
                ..Default::default()
            })
            .unwrap();
        (root, pso)
    };

    let backing = Backing::new();
    let original = [0xff22_5819, 0xff71_2bae];
    let updated = [0xff85_9376, 0xff9a_26d0];
    backing.fill(original);
    let guests = [
        descriptor::TestViewHeap::new(),
        descriptor::TestViewHeap::new(),
    ];
    let heaps = guests.each_ref().map(|g| g.heap());
    let native = heaps.map(|heap| heap.host().unwrap());
    for (i, heap) in heaps.iter().enumerate() {
        let addr = backing.0 as u64 + (i * STRIDE) as u64;
        let mut view = [28, 4, 5768, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        (view[10], view[11]) = (addr as u32, (addr >> 32) as u32);
        descriptor::create_placed_srv(std::ptr::null(), &DESC, &view, heap.handle(0).unwrap());
    }
    let state = State::default();
    let record_refresh = || {
        let list = host.new_list().unwrap();
        for (heap, native) in heaps.into_iter().zip(native) {
            assert!(state.heap_textures(&list, heap, native, None));
        }
        list.close();
        list
    };
    let record = || {
        let list = host.new_list().unwrap();
        let readbacks = native.map(|heap| {
            let output = host.uav_buffer(READ_BYTES).unwrap();
            let readback = host.read_back_buffer(READ_BYTES).unwrap();
            list.keep(&output);
            list.keep(&readback);
            list.keep(&heap.heap);
            // SAFETY: the visible SRV is from the real guest heap. The separate output
            // buffer and readback are retained by this list through the fence.
            unsafe {
                let before = gpu::transition(
                    &output,
                    D3D12_RESOURCE_STATE_COMMON,
                    D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                );
                list.list.ResourceBarrier(&[before]);
                list.list.SetPipelineState(&pso);
                list.list.SetComputeRootSignature(&root);
                list.list.SetDescriptorHeaps(&[Some(heap.heap.clone())]);
                list.list
                    .SetComputeRootDescriptorTable(0, heap.gpu_handle(0));
                list.list
                    .SetComputeRootUnorderedAccessView(1, output.GetGPUVirtualAddress());
                list.list.Dispatch(1, 1, 1);
                let after = gpu::transition(
                    &output,
                    D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                    D3D12_RESOURCE_STATE_COPY_SOURCE,
                );
                list.list.ResourceBarrier(&[after]);
                list.list
                    .CopyBufferRegion(&readback, 0, &output, 0, READ_BYTES);
            }
            readback
        });
        list.close();
        (list, readbacks)
    };
    let check = |label: &str, buffers: &[ID3D12Resource; 2], expected: [u32; 2]| {
        for (i, buffer) in buffers.iter().enumerate() {
            let mut data = std::ptr::null_mut();
            // SAFETY: the submitting test path has finished both GPU copies.
            unsafe {
                buffer.Map(0, None, Some(&mut data)).unwrap();
                let words = std::slice::from_raw_parts(data.cast::<u32>(), PIXELS);
                assert_eq!(words, [expected[i]; PIXELS], "{label}, heap {i}");
                buffer.Unmap(0, Some(&D3D12_RANGE { Begin: 0, End: 0 }));
            }
        }
        eprintln!("T1 {label} readback={expected:08x?} (all pixels)");
    };

    host.execute_sync_internal(&record_refresh());
    let (initial, initial_data) = record();
    host.execute_sync_internal(&initial);
    check("initial", &initial_data, original);

    let (recorded, recorded_data) = record();
    let (flight, flight_data) = record();
    let refresh = host.test_gated_flight(&flight, || {
        backing.fill(updated);
        // The first pass collects the notification. The second prepares both
        // uploads while the earlier GPU read is still pending at the gate.
        let notice = record_refresh();
        crate::frame::test_advance();
        (notice, record_refresh())
    });
    check("in-flight", &flight_data, original);
    host.execute_sync_internal(&recorded);
    check("recorded before remap", &recorded_data, original);

    host.execute_sync_internal(&refresh.0);
    host.execute_sync_internal(&refresh.1);
    let (changed, changed_data) = record();
    host.execute_sync_internal(&changed);
    check("after normal refresh", &changed_data, updated);

    // SAFETY: the final fence completed. Messages are read into aligned owned storage.
    unsafe {
        for i in 0..info.GetNumStoredMessagesAllowedByRetrievalFilter() {
            let mut size = 0;
            info.GetMessage(i, None, &mut size).unwrap();
            let mut data = vec![0usize; size.div_ceil(std::mem::size_of::<usize>())];
            let message = data.as_mut_ptr().cast::<D3D12_MESSAGE>();
            info.GetMessage(i, Some(message), &mut size).unwrap();
            let message = &*message;
            assert!(
                message.Severity.0 > D3D12_MESSAGE_SEVERITY_ERROR.0,
                "InfoQueue {}: {}",
                message.ID.0,
                windows::core::PCSTR(message.pDescription.cast()).display()
            );
        }
    }
}
