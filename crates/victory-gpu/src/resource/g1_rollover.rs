// The plane descriptor page can roll over before an earlier slot ever runs.

use super::*;
use std::sync::atomic::Ordering::Relaxed;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_SAMPLE_DESC};
use windows::core::s;

#[test]
fn depth_plane_uav_visibility_retains_descriptors_through_rollover() {
    let _guard = DEPTH_PLANE_FIXTURE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let verify = std::env::var_os("G1_VERIFY_DEBUG").is_some();
    let Some(host) = crate::host::host() else {
        assert!(!verify, "G1 requires a live D3D12 device");
        eprintln!("Skipping plane page rollover fixture: no host GPU");
        return;
    };
    let _capture = observe_g1_debug(host, verify);
    const VALUES: [f32; 5] = [0.125, 0.25, 0.375, 0.5, 0.625];
    const PITCH: usize = 256;
    const STRIDE: usize = PITCH * 4;
    const READBACK_SIZE: usize = STRIDE * VALUES.len();
    const DEPTH_WRITE: u32 = 0x10;
    let null = std::ptr::null();
    let mut depths = [null; VALUES.len()];
    for depth in &mut depths {
        assert_eq!(
            create_committed(
                null,
                &PROPERTIES,
                0,
                &ResourceDesc {
                    flags: 6,
                    ..texture(4, 4, 20, 1)
                },
                DEPTH_WRITE,
                null.cast(),
                &RESOURCE_IIDS[0],
                depth,
            ),
            S_OK,
        );
    }

    let samples = DXGI_SAMPLE_DESC {
        Count: 1,
        Quality: 0,
    };
    let make = |desc: &D3D12_RESOURCE_DESC, kind, state| {
        let heap = D3D12_HEAP_PROPERTIES {
            Type: kind,
            ..Default::default()
        };
        let mut output: Option<ID3D12Resource> = None;
        // SAFETY: valid resource description and writable output pointer.
        unsafe {
            host.device
                .CreateCommittedResource(
                    &heap,
                    D3D12_HEAP_FLAG_NONE,
                    desc,
                    state,
                    None,
                    &mut output,
                )
                .unwrap();
        }
        output.unwrap()
    };
    let target = make(
        &D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: 4,
            Height: 4,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT(61),
            SampleDesc: samples,
            Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
            ..Default::default()
        },
        D3D12_HEAP_TYPE_DEFAULT,
        D3D12_RESOURCE_STATE_RENDER_TARGET,
    );
    let readback = make(
        &D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: READBACK_SIZE as u64,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: samples,
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        },
        D3D12_HEAP_TYPE_READBACK,
        D3D12_RESOURCE_STATE_COPY_DEST,
    );
    let rtv = host.rtv(Some(&target), None);
    const SHADER: &str = r#"
cbuffer Depth : register(b0) { float depth; }
[RootSignature("RootConstants(num32BitConstants=1,b0)")]
float4 corner(uint i : SV_VertexID) : SV_Position {
    return float4(float(i & 1) * 4.0 - 1.0, float(i >> 1) * 4.0 - 1.0, depth, 1.0);
}
float4 pixel() : SV_Target { return 1.0; }
"#;
    let vs = crate::host::compile(SHADER, s!("corner"), s!("vs_5_1")).unwrap();
    let ps = crate::host::compile(SHADER, s!("pixel"), s!("ps_5_1")).unwrap();
    let code = |bytes: &[u8]| D3D12_SHADER_BYTECODE {
        pShaderBytecode: bytes.as_ptr().cast(),
        BytecodeLength: bytes.len(),
    };
    let mut blend = D3D12_BLEND_DESC::default();
    blend.RenderTarget[0].RenderTargetWriteMask = 0xf;
    let mut formats = [DXGI_FORMAT(0); 8];
    formats[0] = DXGI_FORMAT(61);
    let kind = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
    // SAFETY: all descriptors and compiled bytecode are live through creation.
    let (root, pso, visible_heap, staging_heap, step) = unsafe {
        let root: ID3D12RootSignature = host.device.CreateRootSignature(0, &vs).unwrap();
        let pso: ID3D12PipelineState = host
            .device
            .CreateGraphicsPipelineState(&D3D12_GRAPHICS_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&root),
                VS: code(&vs),
                PS: code(&ps),
                BlendState: blend,
                SampleMask: u32::MAX,
                RasterizerState: D3D12_RASTERIZER_DESC {
                    FillMode: D3D12_FILL_MODE_SOLID,
                    CullMode: D3D12_CULL_MODE_NONE,
                    DepthClipEnable: true.into(),
                    ..Default::default()
                },
                DepthStencilState: D3D12_DEPTH_STENCIL_DESC {
                    DepthEnable: true.into(),
                    DepthFunc: D3D12_COMPARISON_FUNC_EQUAL,
                    DepthWriteMask: D3D12_DEPTH_WRITE_MASK_ZERO,
                    ..Default::default()
                },
                PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
                NumRenderTargets: 1,
                RTVFormats: formats,
                DSVFormat: DXGI_FORMAT(20),
                SampleDesc: samples,
                ..Default::default()
            })
            .unwrap();
        let heap = |flags| -> ID3D12DescriptorHeap {
            host.device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: kind,
                    NumDescriptors: VALUES.len() as u32,
                    Flags: flags,
                    NodeMask: 0,
                })
                .unwrap()
        };
        (
            root,
            pso,
            heap(D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE),
            heap(D3D12_DESCRIPTOR_HEAP_FLAG_NONE),
            host.device.GetDescriptorHandleIncrementSize(kind),
        )
    };

    let list = host.new_list().unwrap();
    list.set_depth_plane_view_page_limit(2);
    let passes_before = PLANES[0].load(Relaxed);
    for (i, (depth, expected)) in depths.iter().copied().zip(VALUES).enumerate() {
        let depth_resource = host_resource(depth).unwrap();
        let plane = twin_plane_resource(depth).expect("a synthetic D32 texture needs a plane twin");
        let dsv = host.dsv(
            depth_resource,
            Some(&D3D12_DEPTH_STENCIL_VIEW_DESC {
                Format: DXGI_FORMAT(20),
                ViewDimension: D3D12_DSV_DIMENSION_TEXTURE2D,
                ..Default::default()
            }),
        );
        let uav = D3D12_UNORDERED_ACCESS_VIEW_DESC {
            Format: DXGI_FORMAT(41),
            ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
            ..Default::default()
        };
        assert!(list.depth_access(depth, true));
        crate::list::ensure_state(&list, depth, DEPTH_WRITE);
        // SAFETY: unique descriptors for each resource, both retained until execute.
        let staging = unsafe {
            list.list
                .ClearDepthStencilView(dsv, D3D12_CLEAR_FLAG_DEPTH, 1.0, 0, None);
            let offset = i * step as usize;
            let staging = D3D12_CPU_DESCRIPTOR_HANDLE {
                ptr: staging_heap.GetCPUDescriptorHandleForHeapStart().ptr + offset,
            };
            let visible = D3D12_CPU_DESCRIPTOR_HANDLE {
                ptr: visible_heap.GetCPUDescriptorHandleForHeapStart().ptr + offset,
            };
            host.device
                .CreateUnorderedAccessView(plane, None, Some(&uav), staging);
            host.device
                .CreateUnorderedAccessView(plane, None, Some(&uav), visible);
            staging
        };
        list.start_twin_command();
        assert!(list.twin_use(depth, true, true));
        // SAFETY: live matching UAVs. Publishing below transitions the UAV before sampling.
        unsafe {
            let gpu = D3D12_GPU_DESCRIPTOR_HANDLE {
                ptr: visible_heap.GetGPUDescriptorHandleForHeapStart().ptr
                    + i as u64 * u64::from(step),
            };
            list.list.SetDescriptorHeaps(&[Some(visible_heap.clone())]);
            list.list
                .ClearUnorderedAccessViewFloat(gpu, staging, plane, &[expected; 4], &[]);
        }
        list.twins_written();
        assert!(list.depth_access(depth, false));
        crate::list::ensure_state(&list, depth, DEPTH_WRITE);

        // The first descriptor pages must remain unchanged as the next probes
        // allocate more pages, with all commands still pending in this list.
        // SAFETY: an open list, live RTV/DSV, and nonoverlapping readback footprints.
        unsafe {
            let l = &list.list;
            l.ClearRenderTargetView(rtv, &[0.0; 4], None);
            l.SetGraphicsRootSignature(&root);
            l.SetGraphicsRoot32BitConstant(0, expected.to_bits(), 0);
            l.SetPipelineState(&pso);
            l.OMSetRenderTargets(1, Some(&rtv), false, Some(&dsv));
            l.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY(4));
            l.RSSetViewports(&[D3D12_VIEWPORT {
                Width: 4.0,
                Height: 4.0,
                MaxDepth: 1.0,
                ..Default::default()
            }]);
            l.RSSetScissorRects(&[RECT {
                left: 0,
                top: 0,
                right: 4,
                bottom: 4,
            }]);
            l.DrawInstanced(3, 1, 0, 0);
            let (write, read) = (
                D3D12_RESOURCE_STATE_RENDER_TARGET,
                D3D12_RESOURCE_STATE_COPY_SOURCE,
            );
            l.ResourceBarrier(&[crate::host::transition(&target, write, read)]);
            let from = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(&target),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    SubresourceIndex: 0,
                },
            };
            let to = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(&readback),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                        Offset: (i * STRIDE) as u64,
                        Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                            Format: DXGI_FORMAT(61),
                            Width: 4,
                            Height: 4,
                            Depth: 1,
                            RowPitch: PITCH as u32,
                        },
                    },
                },
            };
            l.CopyTextureRegion(&to, 0, 0, 0, &from, None);
            l.ResourceBarrier(&[crate::host::transition(&target, read, write)]);
        }
    }
    assert_eq!(list.depth_plane_view_pages(), 3);
    assert_eq!(PLANES[0].load(Relaxed) - passes_before, VALUES.len() as u64);
    list.close();
    host.execute(&[&list]);
    let mut pointer = std::ptr::null_mut();
    // SAFETY: execute waited for the list. Each footprint holds four 256-byte rows.
    let masks: [u16; VALUES.len()] = unsafe {
        readback
            .Map(
                0,
                Some(&D3D12_RANGE {
                    Begin: 0,
                    End: READBACK_SIZE,
                }),
                Some(&mut pointer),
            )
            .unwrap();
        let bytes = std::slice::from_raw_parts(pointer.cast::<u8>(), READBACK_SIZE);
        let result = std::array::from_fn(|i| {
            (0..16).fold(0, |mask, pixel| {
                mask | (u16::from(bytes[i * STRIDE + (pixel / 4) * PITCH + pixel % 4] == 255)
                    << pixel)
            })
        });
        readback.Unmap(0, Some(&D3D12_RANGE { Begin: 0, End: 0 }));
        result
    };
    assert_eq!(
        masks,
        [0xffff; VALUES.len()],
        "stale SRV across descriptor page rollover"
    );
    if verify {
        // SAFETY: a live device on which the test completed.
        unsafe { host.device.GetDeviceRemovedReason() }.expect("device removed");
        assert_eq!(
            G1_DEBUG_ERRORS.load(Relaxed),
            0,
            "D3D12 debug error or corruption"
        );
    }
    eprintln!("G1 depth plane rollover: 5 distinct twins, 3 live pages, coverage={masks:04x?}");
    for depth in depths {
        assert_eq!(slot::<Release>(depth, 0x10)(depth), 0);
    }
}
