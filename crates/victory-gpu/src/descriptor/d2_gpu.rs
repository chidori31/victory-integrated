use super::*;
use windows::core::{s, Interface};

#[test]
fn d2_placed_readback_retains_recorded_bindings() {
    use crate::shadow;
    use windows::Win32::Graphics::Dxgi::*;
    let host = host().expect("D2 requires a D3D12 adapter");
    probe_view_limit();
    let _debug = host.device.cast::<ID3D12DebugDevice>().expect("debug layer");
    let info = host.device.cast::<ID3D12InfoQueue>().expect("debug InfoQueue");
    // SAFETY: queries and the clear of the startup message queue are local to this process.
    unsafe {
        let factory: IDXGIFactory4 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
        let adapter: IDXGIAdapter1 = factory.EnumAdapterByLuid(host.device.GetAdapterLuid()).unwrap();
        let desc = adapter.GetDesc1().unwrap();
        let software = desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0;
        assert_eq!(software, std::env::var_os("VICTORY_D3D12_WARP").is_some());
        eprintln!("D2 adapter={} debug=active", String::from_utf16_lossy(&desc.Description).trim_end_matches('\0'));
        info.ClearStoredMessages();
    }
    let bytes = crate::host::compile(
        r#"
        #define ROOT "DescriptorTable(SRV(t0)), DescriptorTable(UAV(u0))"
        ByteAddressBuffer source : register(t0);
        RWByteAddressBuffer dest : register(u0);
        [RootSignature(ROOT)]
        [numthreads(1,1,1)]
        void main() { dest.Store(0, source.Load(0) ^ 0xa5a5a5a5); }
        "#,
        s!("main"),
        s!("cs_5_1"),
    ).unwrap();
    // SAFETY: compiled shader bytes live through both creation calls.
    let (root, pso): (ID3D12RootSignature, ID3D12PipelineState) = unsafe {
        let root = host.device.CreateRootSignature(0, &bytes).unwrap();
        let pso = host.device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
            pRootSignature: std::mem::transmute_copy(&root),
            CS: D3D12_SHADER_BYTECODE { pShaderBytecode: bytes.as_ptr().cast(), BytecodeLength: bytes.len() },
            ..Default::default()
        }).unwrap();
        (root, pso)
    };
    struct Backing(Vec<u64>, [u64; 4]);
    impl Drop for Backing {
        fn drop(&mut self) {
            for &addr in &self.1 {
                shadow::unregister(addr as usize, addr);
            }
        }
    }
    let mut memory = vec![0u64; 5 * 4096 / 8];
    let base = (memory.as_mut_ptr() as u64).next_multiple_of(4096);
    let addrs = [base, base + 4096, base + 8192, base + 12288];
    let mut backing = Backing(memory, addrs);
    let index = |addr| (addr - backing.0.as_ptr() as u64) as usize / 8;
    let a = index(addrs[0]);
    let b = index(addrs[2]);
    let old_out = index(addrs[1]);
    let new_out = index(addrs[3]);
    backing.0[a] = 0x11223344;
    backing.0[b] = 0x55667788;
    for &addr in &addrs {
        shadow::register(addr as usize, addr, 4096);
    }
    let heap = HostHeap::new(false, 4).expect("shader visible heap");
    let first = heap.dynamic(4).expect("four immutable slots");
    let list = host.new_list().unwrap();
    let mut guest = [[0u64; 4]; 2];
    let resource = [1, 0, 0, 0, 4096, 0, 1, 0x10001, 0, 1, 0, 1, 0, 0];
    let bind = |list: &crate::host::HostList| {
            // SAFETY: resources, the root and the heap stay live through both dispatches and the fence.
        unsafe {
            list.list.SetPipelineState(&pso);
            list.list.SetComputeRootSignature(&root);
            list.list.SetDescriptorHeaps(&[Some(heap.heap.clone())]);
        }
    };
    let record = |list: &crate::host::HostList, guest: &mut [[u64; 4]; 2], pass: usize, pair: &[u64]| {
        for (uav, &addr) in pair.iter().enumerate() {
            let n = (pass * 2 + uav) as u32;
            let handle = guest[uav].as_mut_ptr() as u64;
            let mut desc = if uav == 0 {
                [39, 1, 5768, 0, 0, 0, 1024, 0, 1, 0, 0, 0, 0, 0, 0, 0]
            } else {
                [39, 1, 0, 0, 1024, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]
            };
            (desc[10], desc[11]) = (addr as u32, (addr >> 32) as u32);
            let create = if uav == 0 { crate::descriptor::create_placed_srv } else { crate::descriptor::create_placed_uav };
            create(std::ptr::null(), &resource, &desc, handle);
            let canonical = guest[uav];
            let mut noisy = resource;
            (noisy[1], noisy[13], desc[9]) = (0xaabbccdd, 0xf0f0f0f0, 0x12345678);
            if uav == 0 { desc[3] = 0x87654321; }
            create(std::ptr::null(), &noisy, &desc, handle);
            assert_eq!(guest[uav], canonical);
            let view = crate::descriptor::view(handle).expect("resolved placed record");
            heap.make_at(first + n, &view);
            let (copy, at, len) = buffer_copy(&view).expect("placed buffer shadow");
            copy.refresh(list, at, len);
            if uav != 0 {
                copy.gpu_writes(list, at, len);
            }
        }
        // SAFETY: these are distinct populated slots, which the next guest rewrite does not touch.
        unsafe {
            list.list.SetComputeRootDescriptorTable(0, heap.gpu_handle(first + pass as u32 * 2));
            list.list.SetComputeRootDescriptorTable(1, heap.gpu_handle(first + pass as u32 * 2 + 1));
            list.list.Dispatch(1, 1, 1);
        }
    };
    bind(&list);
    for (pass, pair) in addrs.chunks_exact(2).enumerate() {
        record(&list, &mut guest, pass, pair);
    }
    // Releasing the old guest identities must not invalidate already-recorded native slots.
    for &addr in &addrs[..2] {
        shadow::unregister(addr as usize, addr);
    }
    list.close();
    host.execute_sync_internal(&list);
    let values = [backing.0[old_out] as u32, backing.0[new_out] as u32];
    assert_eq!(values, [0xb48796e1, 0xf0c3d22d]);
    eprintln!("D2 readback={values:08x?}");

    drop(list);
    // Both old guest mappings have been unregistered and the first native list
    // completed. Register new identities at the same backing addresses.
    backing.0[a] = 0xaabbccdd;
    backing.0[old_out] = 0;
    for &addr in &addrs[..2] {
        shadow::register(addr as usize, addr, 4096);
    }
    let remapped = host.new_list().unwrap();
    bind(&remapped);
    record(&remapped, &mut guest, 0, &addrs[..2]);
    remapped.close();
    host.execute_sync_internal(&remapped);
    assert_eq!(backing.0[old_out] as u32, 0x0f1e6978);
    assert_eq!(backing.0[new_out] as u32, values[1]);
    eprintln!("D2 reused-address readback={:08x}", backing.0[old_out]);
    // SAFETY: the queue has completed, and messages are read into aligned owned buffers.
    unsafe {
        for i in 0..info.GetNumStoredMessagesAllowedByRetrievalFilter() {
            let mut size = 0;
            info.GetMessage(i, None, &mut size).unwrap();
            let mut data = vec![0usize; size.div_ceil(std::mem::size_of::<usize>())];
            let message = data.as_mut_ptr().cast::<D3D12_MESSAGE>();
            info.GetMessage(i, Some(message), &mut size).unwrap();
            let message = &*message;
            assert!(message.Severity.0 > D3D12_MESSAGE_SEVERITY_ERROR.0,
                "InfoQueue {}: {}", message.ID.0, windows::core::PCSTR(message.pDescription.cast()).display());
        }
    }
}
