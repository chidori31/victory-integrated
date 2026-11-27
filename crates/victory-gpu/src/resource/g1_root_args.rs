use super::*;

/// A queued plane pass overwrites the native list's draw state. The next guest
/// bind must reissue it even though the guest selected the same pipeline.
#[test]
fn depth_plane_uav_visibility_restores_guest_root_arguments() {
    use crate::pipeline::host::{HostPipeline, Stage};
    use crate::pipeline::{Shader, Translated};
    use victory_shader::emit::{HostShader, UserData};
    use victory_shader::{HwStage, RootType};
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Direct3D12::*;
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_SAMPLE_DESC};

    let _guard = DEPTH_PLANE_FIXTURE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let verify = std::env::var_os("G1_VERIFY_DEBUG").is_some();
    let Some(host) = crate::host::host() else {
        assert!(!verify, "G1 requires a D3D12 device");
        return;
    };
    // Probing the adapter's shader-visible heap limit intentionally attempts
    // oversized allocations. Finish it before checking the draw's debug stream.
    crate::descriptor::host::probe_view_limit();
    let _capture = observe_g1_debug(host, verify);
    let dxc = std::env::var_os("VICTORY_PC_DXC")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            victory_shader::emit::validator::Validator::default_path()
                .map(|path| path.with_file_name("dxc.exe"))
        });
    let Some(dxc) = dxc.filter(|path| path.is_file()) else {
        assert!(!verify, "G1 root-argument fixture requires SDK dxc.exe");
        return;
    };
    let null = std::ptr::null();
    let make = |format, flags, state| {
        let desc = ResourceDesc {
            flags,
            ..texture(4, 4, format, 1)
        };
        let mut res = null;
        assert_eq!(
            create_committed(
                null,
                &PROPERTIES,
                0,
                &desc,
                state,
                null.cast(),
                &RESOURCE_IIDS[0],
                &mut res
            ),
            S_OK
        );
        res
    };
    let depth = make(118, 6, 0x10);
    let Some(plane) = twin_plane_resource(depth) else {
        assert!(!verify, "G1 requires a depth twin");
        return;
    };
    let colors = [make(61, 1, 4), make(61, 1, 4)];
    const SHADER: &str = r#"
#define RS "RootFlags(CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED | SAMPLER_HEAP_DIRECTLY_INDEXED), RootConstants(num32BitConstants=4,b0), CBV(b1)"
cbuffer Data : register(b0) { uint4 args; };
cbuffer View : register(b1) { uint cbv; };
[RootSignature(RS)]
float4 corner(uint i : SV_VertexID) : SV_Position {
    return float4(float(i & 1) * 2.0 - 1.0, float(i >> 1) * 2.0 - 1.0, 65.0 * asfloat(0x37800080), 1);
}
[RootSignature(RS)]
float4 lit() : SV_Target {
    Texture2D<float> source = ResourceDescriptorHeap[args.y >> 5];
    SamplerState fixture_sampler = SamplerDescriptorHeap[args.z >> 4];
    uint mask = args.x == 7 ? 1 : 0;
    if (cbv == 19) mask |= 2;
    if (abs(source.Load(int3(0,0,0)) - 0.25) < 0.004) mask |= 4;
    if (abs(source.SampleLevel(fixture_sampler, float2(-1.0,-1.0), 0) - 0.75) < 0.004) mask |= 8;
    return float4(mask / 255.0, 0, 0, 1);
}
"#;
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join("bindings.hlsl");
    std::fs::write(&source, SHADER).unwrap();
    let compile = |profile, entry| {
        let out = scratch.path().join(format!("{profile}.dxil"));
        let result = std::process::Command::new(&dxc)
            .args(["-nologo", "-T", profile, "-E", entry, "-Fo"])
            .arg(&out)
            .arg(&source)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        std::fs::read(out).unwrap()
    };
    let vs = compile("vs_6_6", "corner");
    let ps = compile("ps_6_6", "lit");
    let translated = Translated {
        host: HostShader {
            stage: HwStage::Ps,
            dxil: ps.clone(),
            user_data: vec![
                UserData {
                    index: 0,
                    slot: 0,
                    root: RootType::Constants,
                    dword: 0,
                },
                UserData {
                    index: 1,
                    slot: 2,
                    root: RootType::Table,
                    dword: 0,
                },
                UserData {
                    index: 2,
                    slot: 3,
                    root: RootType::Table,
                    dword: 0,
                },
            ],
            samplers: Vec::new(),
            static_samplers: Vec::new(),
            root_cbvs: vec![1],
            root_srvs: Vec::new(),
            root_uavs: Vec::new(),
            root_indexed_views: Vec::new(),
        },
        threads: None,
        used: Vec::new(),
        tables: crate::draw::TablePlan::new(&[], &[]),
        may_index_heap: true,
        stores: false,
        stores_by_address: false,
        picks: Default::default(),
    };
    let bytes = |b: &[u8]| D3D12_SHADER_BYTECODE {
        pShaderBytecode: b.as_ptr().cast(),
        BytecodeLength: b.len(),
    };
    let mut blend = D3D12_BLEND_DESC::default();
    blend.RenderTarget[0].RenderTargetWriteMask = 0xf;
    let mut formats = [DXGI_FORMAT(0); 8];
    formats[0] = DXGI_FORMAT(61);
    // SAFETY: the device is live and all description data outlives creation.
    let pipe = unsafe {
        let root: ID3D12RootSignature = host.device.CreateRootSignature(0, &vs).unwrap();
        let pso = host
            .device
            .CreateGraphicsPipelineState(&D3D12_GRAPHICS_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&root),
                VS: bytes(&vs),
                PS: bytes(&ps),
                BlendState: blend,
                SampleMask: u32::MAX,
                RasterizerState: D3D12_RASTERIZER_DESC {
                    FillMode: D3D12_FILL_MODE_SOLID,
                    CullMode: D3D12_CULL_MODE_NONE,
                    DepthClipEnable: true.into(),
                    ..Default::default()
                },
                PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
                DSVFormat: DXGI_FORMAT(45),
                DepthStencilState: D3D12_DEPTH_STENCIL_DESC {
                    DepthEnable: true.into(),
                    DepthWriteMask: D3D12_DEPTH_WRITE_MASK_ZERO,
                    DepthFunc: D3D12_COMPARISON_FUNC_EQUAL,
                    ..Default::default()
                },
                NumRenderTargets: 1,
                RTVFormats: formats,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                ..Default::default()
            })
            .unwrap();
        HostPipeline {
            compute: false,
            mesh: false,
            pso,
            root,
            stages: vec![Stage {
                shader: Shader::synthetic(translated),
                user_data: Some((0, 4)),
                root_cbvs: vec![(1, 1)],
                root_srvs: Vec::new(),
                root_uavs: Vec::new(),
            }],
            slots: 0,
            inputs: Vec::new(),
            rects: false,
            name: "G1 graphics root bindings".into(),
            state: String::new(),
        }
    };
    let list = host.new_list().unwrap();
    let rtv = D3D12_RENDER_TARGET_VIEW_DESC {
        Format: DXGI_FORMAT(61),
        ViewDimension: D3D12_RTV_DIMENSION_TEXTURE2D,
        ..Default::default()
    };
    for res in colors {
        crate::list::ensure_state(&list, res, 4);
        let handle = host.rtv(host_resource(res), Some(&rtv));
        // SAFETY: clear a live R8 render target in the render target state.
        unsafe { list.list.ClearRenderTargetView(handle, &[0.; 4], None) };
    }

    let sampled = make(61, 1, 4);
    crate::list::ensure_state(&list, sampled, 4);
    let sample_target = host.rtv(host_resource(sampled), Some(&rtv));
    // SAFETY: a live render target, transitioned to its sample state after clear.
    unsafe {
        list.list
            .ClearRenderTargetView(sample_target, &[0.25, 0., 0., 1.], None)
    };
    crate::list::ensure_state(&list, sampled, 0x80);

    let mut constants = null;
    assert_eq!(
        create_committed(
            null,
            &PROPERTIES,
            0,
            &buffer(256),
            0,
            null.cast(),
            &RESOURCE_IIDS[0],
            &mut constants,
        ),
        S_OK
    );
    let address = gpu_address(constants);
    assert_ne!(address, 0);
    // SAFETY: this address names the writable local bytes of the 256-byte guest buffer.
    unsafe { (address as *mut u32).write(19) };

    // The extended guest heap description includes its optional placement, here
    // intentionally absent. Slots are distinct nonzero offsets in both heaps.
    let guest_heap = |kind| {
        let desc = [kind, 8, 1, 0, 0, 0, 0, 0];
        let mut heap = null;
        assert_eq!(
            crate::descriptor::create_heap(
                null,
                desc.as_ptr().cast(),
                &crate::object::IUNKNOWN,
                &mut heap
            ),
            S_OK
        );
        heap
    };
    let views = guest_heap(0);
    let samplers = guest_heap(1);
    let guest_views = crate::descriptor::heap(views);
    let guest_samplers = crate::descriptor::heap(samplers);
    let view_heap = &guest_views.host().unwrap().heap;
    let sampler_heap = &guest_samplers.host().unwrap().heap;
    const VIEW_SLOT: u32 = 2;
    const SAMPLER_SLOT: u32 = 3;
    // SAFETY: these live shader-visible heaps have the requested slots. The SRV
    // points to the initialized synthetic texture and the sampler is nonstatic.
    unsafe {
        let cpu = |h: &ID3D12DescriptorHeap, kind, index| D3D12_CPU_DESCRIPTOR_HANDLE {
            ptr: h.GetCPUDescriptorHandleForHeapStart().ptr
                + (host.device.GetDescriptorHandleIncrementSize(kind) * index) as usize,
        };
        host.device.CreateShaderResourceView(
            host_resource(sampled).unwrap(),
            Some(&D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: DXGI_FORMAT(61),
                ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                    Texture2D: D3D12_TEX2D_SRV {
                        MipLevels: 1,
                        ..Default::default()
                    },
                },
            }),
            cpu(view_heap, D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, VIEW_SLOT),
        );
        host.device.CreateSampler(
            &D3D12_SAMPLER_DESC {
                Filter: D3D12_FILTER_MIN_MAG_MIP_POINT,
                AddressU: D3D12_TEXTURE_ADDRESS_MODE_BORDER,
                AddressV: D3D12_TEXTURE_ADDRESS_MODE_BORDER,
                AddressW: D3D12_TEXTURE_ADDRESS_MODE_BORDER,
                ComparisonFunc: D3D12_COMPARISON_FUNC_ALWAYS,
                BorderColor: [0.75, 0., 0., 1.],
                MaxAnisotropy: 1,
                MinLOD: 0.,
                MaxLOD: f32::MAX,
                ..Default::default()
            },
            cpu(
                sampler_heap,
                D3D12_DESCRIPTOR_HEAP_TYPE_SAMPLER,
                SAMPLER_SLOT,
            ),
        );
    }
    let mut color_slot = [0u64; 14];
    let handle = color_slot.as_mut_ptr() as u64;
    let guest_view = [61, 4, 0, 0, 0, 0];
    crate::descriptor::create_rtv(null, colors[0], &guest_view, handle);
    let mut state = crate::draw::State::default();
    state.set_heaps(&[views, samplers]);
    state.set_constants(false, 0, &[7], 0);
    state.set_view(false, 1, address);
    state.set_table(false, 2, guest_views.handle(VIEW_SLOT).unwrap());
    state.set_table(false, 3, guest_samplers.handle(SAMPLER_SLOT).unwrap());
    let mut depth_slot = [0u64; 14];
    let depth_handle = depth_slot.as_mut_ptr() as u64;
    crate::descriptor::create_dsv(null, depth, &[45, 3, 0, 0, 0, 0], depth_handle);
    state.set_targets(&list, &[handle], depth_handle);
    state.set_topology(&list, 5); // triangle strip
    state.set_viewports(
        &list,
        &[D3D12_VIEWPORT {
            TopLeftX: 1.,
            Width: 3.,
            Height: 3.,
            MaxDepth: 1.,
            ..Default::default()
        }],
    );
    state.set_scissors(
        &list,
        &[RECT {
            left: 0,
            top: 1,
            right: 3,
            bottom: 4,
        }],
    );
    assert!(state.bind(&list, &pipe, false));
    // OM captured A earlier. The title may reuse its CPU descriptor for B now.
    crate::descriptor::create_rtv(null, colors[1], &guest_view, handle);

    // A real UAV clear leaves a pending plane pass. Its own RTVs, viewport,
    // scissors, list topology, pipeline, root and heap replace the guest state.
    assert!(list.twin_use(depth, true, true));
    let heap = |flags| unsafe {
        host.device
            .CreateDescriptorHeap::<ID3D12DescriptorHeap>(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                NumDescriptors: 1,
                Flags: flags,
                ..Default::default()
            })
            .unwrap()
    };
    let visible = heap(D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE);
    let cpu = heap(D3D12_DESCRIPTOR_HEAP_FLAG_NONE);
    let uav = D3D12_UNORDERED_ACCESS_VIEW_DESC {
        Format: DXGI_FORMAT(57),
        ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
        ..Default::default()
    };
    // SAFETY: matching descriptors on two live heaps name this plane in UAV state.
    unsafe {
        for h in [&visible, &cpu] {
            host.device.CreateUnorderedAccessView(
                plane,
                None,
                Some(&uav),
                h.GetCPUDescriptorHandleForHeapStart(),
            );
        }
        list.list.SetDescriptorHeaps(&[Some(visible.clone())]);
        list.list.ClearUnorderedAccessViewUint(
            visible.GetGPUDescriptorHandleForHeapStart(),
            cpu.GetCPUDescriptorHandleForHeapStart(),
            plane,
            &[65; 4],
            &[],
        );
    }
    list.twins_written();
    let before = PLANES[0].load(std::sync::atomic::Ordering::Relaxed);
    assert!(state.bind(&list, &pipe, false));
    assert_eq!(
        PLANES[0].load(std::sync::atomic::Ordering::Relaxed),
        before + 1
    );
    // As prepare_for does after bind, put the DSV back into its draw state.
    // This barrier does not rebind any root argument, target or heap.
    crate::list::ensure_state(&list, depth, 0x10);
    // SAFETY: the production bind above is solely responsible for restoring the draw.
    unsafe { list.list.DrawInstanced(4, 1, 0, 0) };

    let mut pixels = [[0u8; 16]; 2];
    for (res, dst) in colors.into_iter().zip(&mut pixels) {
        let readback = host.read_back_buffer(1024).unwrap();
        crate::list::ensure_state(&list, res, 0x800);
        let src = host_resource(res).unwrap();
        // SAFETY: copy a whole 4x4 texture to a live, aligned readback footprint.
        unsafe {
            let from = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(src),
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
                        Offset: 0,
                        Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                            Format: DXGI_FORMAT(61),
                            Width: 4,
                            Height: 4,
                            Depth: 1,
                            RowPitch: 256,
                        },
                    },
                },
            };
            list.list.CopyTextureRegion(&to, 0, 0, 0, &from, None);
        }
        list.defer_read_back(readback, dst.as_mut_ptr(), [4, 4, 4]);
    }
    list.close();
    host.execute(&[&list]);
    // Viewport x=1..4,y=0..3 and scissor x=0..3,y=1..4 intersect at 2x2.
    assert_eq!(
        pixels[0],
        [0, 0, 0, 0, 0, 15, 15, 0, 0, 15, 15, 0, 0, 0, 0, 0],
        "bits 0–3 independently prove root constants, CBV, SRV and sampler reads"
    );
    assert_eq!(
        pixels[1], [0; 16],
        "restoration followed rewritten guest RTV"
    );
    drop(state);
    drop(list);
    for resource in [
        views, samplers, constants, sampled, depth, colors[0], colors[1],
    ] {
        slot::<Release>(resource, 0x10)(resource);
    }
    if verify {
        unsafe { host.device.GetDeviceRemovedReason() }.expect("device removed");
        assert_eq!(
            G1_DEBUG_ERRORS.load(std::sync::atomic::Ordering::Relaxed),
            0
        );
        eprintln!(
            "G1 State::bind original_RTV=0660 rewritten_RTV=0000 bindings_mask=15 depth_passes=1 debug_errors=0"
        );
    }
}
