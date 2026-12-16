//! Vulkan backend (ash). Milestone 01: swapchain, depth, render pass, one pipeline,
//! cube mesh drawn with push constants, 2 frames in flight, swapchain recreation.
use super::mesh::Vertex;
use crate::assets;
use crate::camera::NEAR;
use crate::sky;
use ash::khr;
use ash::vk;
use glam::{Mat4, Vec3, Vec4};
use std::any::Any;
use std::ffi::c_void;
use std::io::Cursor;
use std::time::Instant;

type Res<T> = Result<T, String>;

trait Ctx<T> {
    fn ctx(self, what: &str) -> Res<T>;
}
impl<T> Ctx<T> for Result<T, vk::Result> {
    fn ctx(self, what: &str) -> Res<T> {
        self.map_err(|e| format!("{what}: {e:?}"))
    }
}

const FRAMES: usize = 2;
const PUSH_SIZE: u32 = 128; // mat4 + camera + params + params2 + sun (see shaders/common.glsl)

struct Core {
    instance: ash::Instance,
    device: ash::Device,
    surface_loader: khr::surface::Instance,
    swapchain_loader: khr::swapchain::Device,
    surface: vk::SurfaceKHR,
    pdev: vk::PhysicalDevice,
    mem_props: vk::PhysicalDeviceMemoryProperties,
    queue: vk::Queue,
    depth_format: vk::Format,
}

/// Handle to a mesh owned by the renderer (one GPU buffer: vertices followed by u32 indices).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshId(pub(crate) usize);

struct MeshSlot {
    buf: vk::Buffer,
    mem: vk::DeviceMemory,
    index_offset: u64,
    index_count: u32,
    water_offset: u64,
    water_count: u32,
}

fn destroy_slot(core: &Core, slot: MeshSlot) {
    unsafe {
        core.device.destroy_buffer(slot.buf, None);
        core.device.free_memory(slot.mem, None);
    }
}

/// Uploads the ground atlas to a device-local image (one-off, blocks until the copy has finished).
fn create_atlas(core: &Core, pool: vk::CommandPool) -> Res<(vk::Image, vk::DeviceMemory, vk::ImageView)> {
    let (w, h) = (assets::ATLAS_W, assets::ATLAS_H);
    let (staging, staging_mem) = make_buffer(core, assets::ATLAS_RGBA, vk::BufferUsageFlags::TRANSFER_SRC)?;
    let extent = vk::Extent3D {
        width: w,
        height: h,
        depth: 1,
    };
    let range = vk::ImageSubresourceRange {
        aspect_mask: vk::ImageAspectFlags::COLOR,
        base_mip_level: 0,
        level_count: 1,
        base_array_layer: 0,
        layer_count: 1,
    };
    unsafe {
        let image = core
            .device
            .create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(vk::Format::R8G8B8A8_UNORM)
                    .extent(extent)
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::SAMPLED)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE)
                    .initial_layout(vk::ImageLayout::UNDEFINED),
                None,
            )
            .ctx("atlas image")?;
        let req = core.device.get_image_memory_requirements(image);
        let mem = core
            .device
            .allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(find_memory(
                        core,
                        req.memory_type_bits,
                        vk::MemoryPropertyFlags::DEVICE_LOCAL,
                    )?),
                None,
            )
            .ctx("atlas memory")?;
        core.device.bind_image_memory(image, mem, 0).ctx("bind atlas")?;

        let cb = core
            .device
            .allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(pool)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(1),
            )
            .ctx("upload command buffer")?[0];
        core.device
            .begin_command_buffer(
                cb,
                &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )
            .ctx("begin upload")?;
        let to_dst = vk::ImageMemoryBarrier::default()
            .old_layout(vk::ImageLayout::UNDEFINED)
            .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(image)
            .subresource_range(range)
            .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE);
        core.device.cmd_pipeline_barrier(
            cb,
            vk::PipelineStageFlags::TOP_OF_PIPE,
            vk::PipelineStageFlags::TRANSFER,
            vk::DependencyFlags::empty(),
            &[],
            &[],
            &[to_dst],
        );
        let copy = vk::BufferImageCopy {
            buffer_offset: 0,
            buffer_row_length: 0,
            buffer_image_height: 0,
            image_subresource: vk::ImageSubresourceLayers {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                mip_level: 0,
                base_array_layer: 0,
                layer_count: 1,
            },
            image_offset: vk::Offset3D { x: 0, y: 0, z: 0 },
            image_extent: extent,
        };
        core.device
            .cmd_copy_buffer_to_image(cb, staging, image, vk::ImageLayout::TRANSFER_DST_OPTIMAL, &[copy]);
        let to_read = vk::ImageMemoryBarrier::default()
            .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(image)
            .subresource_range(range)
            .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
            .dst_access_mask(vk::AccessFlags::SHADER_READ);
        core.device.cmd_pipeline_barrier(
            cb,
            vk::PipelineStageFlags::TRANSFER,
            vk::PipelineStageFlags::FRAGMENT_SHADER,
            vk::DependencyFlags::empty(),
            &[],
            &[],
            &[to_read],
        );
        core.device.end_command_buffer(cb).ctx("end upload")?;
        let cbs = [cb];
        core.device
            .queue_submit(
                core.queue,
                &[vk::SubmitInfo::default().command_buffers(&cbs)],
                vk::Fence::null(),
            )
            .ctx("submit upload")?;
        core.device.queue_wait_idle(core.queue).ctx("wait upload")?;
        core.device.free_command_buffers(pool, &cbs);
        core.device.destroy_buffer(staging, None);
        core.device.free_memory(staging_mem, None);

        let view = core
            .device
            .create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(image)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(vk::Format::R8G8B8A8_UNORM)
                    .subresource_range(range),
                None,
            )
            .ctx("atlas view")?;
        Ok((image, mem, view))
    }
}

/// Per-frame sky state sent with every draw.
#[derive(Clone, Copy)]
struct FrameSky {
    cam: Vec3,
    time: f32,
    /// xyz: unit vector towards the sun, w: cloud cover.
    sun: Vec4,
    /// Profiling switches (bit mask as f32), see `dbg_on` in shaders/common.glsl.
    debug: f32,
}

/// Push constants shared by all pipelines: mvp (the sky pass sends the inverse view-projection), camera position,
/// (time, chunk origin x/z), water frame UV size, sun direction + cloud cover. Layout: shaders/common.glsl.
fn push_draw_constants(
    dev: &ash::Device,
    cb: vk::CommandBuffer,
    layout: vk::PipelineLayout,
    mvp: Mat4,
    origin: Vec3,
    sky: FrameSky,
) {
    let [fu, fv] = assets::WATER_FRAME_UV;
    let mut pc = [0f32; 32];
    pc[..16].copy_from_slice(&mvp.to_cols_array());
    pc[16..20].copy_from_slice(&[sky.cam.x, sky.cam.y, sky.cam.z, 0.0]);
    pc[20..24].copy_from_slice(&[sky.time, origin.x, origin.z, 0.0]);
    pc[24..28].copy_from_slice(&[fu, fv, sky.debug, 0.0]);
    pc[28..32].copy_from_slice(&sky.sun.to_array());
    // SAFETY: `pc` is plain f32 data and PUSH_SIZE equals its size in bytes.
    unsafe {
        let bytes = std::slice::from_raw_parts(pc.as_ptr() as *const u8, PUSH_SIZE as usize);
        dev.cmd_push_constants(
            cb,
            layout,
            vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
            0,
            bytes,
        );
    }
}

/// Frees retired meshes once the frames that could still be reading them have finished.
fn reap(core: &Core, retired: &mut Vec<(u8, MeshSlot)>) {
    let mut i = 0;
    while i < retired.len() {
        retired[i].0 -= 1;
        if retired[i].0 == 0 {
            let (_, slot) = retired.swap_remove(i);
            destroy_slot(core, slot);
        } else {
            i += 1;
        }
    }
}

struct Swap {
    swapchain: vk::SwapchainKHR,
    extent: vk::Extent2D,
    views: Vec<vk::ImageView>,
    depth_image: vk::Image,
    depth_mem: vk::DeviceMemory,
    depth_view: vk::ImageView,
    framebuffers: Vec<vk::Framebuffer>,
    render_finished: Vec<vk::Semaphore>,
}

pub struct Renderer {
    _entry: ash::Entry,
    core: Core,
    _window_owner: Box<dyn Any + Send>,
    format: vk::Format,
    render_pass: vk::RenderPass,
    pipeline_layout: vk::PipelineLayout,
    water_pipeline: vk::Pipeline,
    sky_pipeline: vk::Pipeline,
    start: Instant,
    pipeline: vk::Pipeline,
    cmd_pool: vk::CommandPool,
    cmd_bufs: Vec<vk::CommandBuffer>,
    image_available: Vec<vk::Semaphore>,
    in_flight: Vec<vk::Fence>,
    tex_image: vk::Image,
    tex_mem: vk::DeviceMemory,
    tex_view: vk::ImageView,
    sampler: vk::Sampler,
    set_layout: vk::DescriptorSetLayout,
    desc_pool: vk::DescriptorPool,
    desc_set: vk::DescriptorSet,
    meshes: Vec<Option<MeshSlot>>,
    free_slots: Vec<usize>,
    retired: Vec<(u8, MeshSlot)>,
    swap: Option<Swap>,
    needs_recreate: bool,
    frame: usize,
    /// GPU timestamps: 4 per frame in flight (start, after opaque, after sky, after water).
    ts_pool: vk::QueryPool,
    ts_ms_per_tick: f32,
    /// Valid-bit mask of the queue's timestamps; 0 when timestamps are unsupported.
    ts_mask: u64,
    ts_written: [bool; FRAMES],
    /// Smoothed GPU milliseconds: opaque, sky, water.
    gpu_ms: [f32; 3],
    debug_bits: u32,
}

fn find_memory(core: &Core, bits: u32, flags: vk::MemoryPropertyFlags) -> Res<u32> {
    (0..core.mem_props.memory_type_count)
        .find(|&i| bits & (1 << i) != 0 && core.mem_props.memory_types[i as usize].property_flags.contains(flags))
        .ok_or_else(|| "no suitable memory type".to_string())
}

fn make_buffer<T: Copy>(core: &Core, data: &[T], usage: vk::BufferUsageFlags) -> Res<(vk::Buffer, vk::DeviceMemory)> {
    let size = std::mem::size_of_val(data) as u64;
    unsafe {
        let info = vk::BufferCreateInfo::default()
            .size(size)
            .usage(usage)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        let buf = core.device.create_buffer(&info, None).ctx("create_buffer")?;
        let req = core.device.get_buffer_memory_requirements(buf);
        let ty = find_memory(
            core,
            req.memory_type_bits,
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
        )?;
        let alloc = vk::MemoryAllocateInfo::default()
            .allocation_size(req.size)
            .memory_type_index(ty);
        let mem = core
            .device
            .allocate_memory(&alloc, None)
            .ctx("allocate buffer memory")?;
        core.device.bind_buffer_memory(buf, mem, 0).ctx("bind_buffer_memory")?;
        let ptr = core
            .device
            .map_memory(mem, 0, size, vk::MemoryMapFlags::empty())
            .ctx("map_memory")?;
        std::ptr::copy_nonoverlapping(data.as_ptr() as *const u8, ptr as *mut u8, size as usize);
        core.device.unmap_memory(mem);
        Ok((buf, mem))
    }
}

fn choose_format(core: &Core) -> Res<vk::SurfaceFormatKHR> {
    let formats = unsafe {
        core.surface_loader
            .get_physical_device_surface_formats(core.pdev, core.surface)
    }
    .ctx("surface formats")?;
    formats
        .iter()
        .copied()
        .find(|f| {
            (f.format == vk::Format::B8G8R8A8_UNORM || f.format == vk::Format::R8G8B8A8_UNORM)
                && f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR
        })
        .or_else(|| formats.first().copied())
        .ok_or_else(|| "no surface formats".to_string())
}

fn destroy_swap_parts(core: &Core, s: &Swap) {
    unsafe {
        for &f in &s.framebuffers {
            core.device.destroy_framebuffer(f, None);
        }
        core.device.destroy_image_view(s.depth_view, None);
        core.device.destroy_image(s.depth_image, None);
        core.device.free_memory(s.depth_mem, None);
        for &v in &s.views {
            core.device.destroy_image_view(v, None);
        }
        for &sem in &s.render_finished {
            core.device.destroy_semaphore(sem, None);
        }
    }
}

fn create_swap(
    core: &Core,
    format: vk::Format,
    render_pass: vk::RenderPass,
    old: vk::SwapchainKHR,
) -> Res<Option<Swap>> {
    unsafe {
        let caps = core
            .surface_loader
            .get_physical_device_surface_capabilities(core.pdev, core.surface)
            .ctx("surface caps")?;
        let extent = caps.current_extent;
        if extent.width == 0 || extent.height == 0 || extent.width == u32::MAX {
            return Ok(None);
        }
        let mut count = caps.min_image_count + 1;
        if caps.max_image_count > 0 {
            count = count.min(caps.max_image_count);
        }
        let alpha = if caps
            .supported_composite_alpha
            .contains(vk::CompositeAlphaFlagsKHR::OPAQUE)
        {
            vk::CompositeAlphaFlagsKHR::OPAQUE
        } else {
            vk::CompositeAlphaFlagsKHR::INHERIT
        };
        // IDENTITY lets Android's compositor handle display rotation: always correct orientation.
        let transform = if caps
            .supported_transforms
            .contains(vk::SurfaceTransformFlagsKHR::IDENTITY)
        {
            vk::SurfaceTransformFlagsKHR::IDENTITY
        } else {
            caps.current_transform
        };
        let info = vk::SwapchainCreateInfoKHR::default()
            .surface(core.surface)
            .min_image_count(count)
            .image_format(format)
            .image_color_space(vk::ColorSpaceKHR::SRGB_NONLINEAR)
            .image_extent(extent)
            .image_array_layers(1)
            .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(transform)
            .composite_alpha(alpha)
            .present_mode(vk::PresentModeKHR::FIFO)
            .clipped(true)
            .old_swapchain(old);
        let swapchain = core
            .swapchain_loader
            .create_swapchain(&info, None)
            .ctx("create_swapchain")?;
        let images = core
            .swapchain_loader
            .get_swapchain_images(swapchain)
            .ctx("swapchain images")?;

        let mut views = Vec::new();
        for &img in &images {
            let vi = vk::ImageViewCreateInfo::default()
                .image(img)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(format)
                .subresource_range(vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1,
                });
            views.push(core.device.create_image_view(&vi, None).ctx("color view")?);
        }

        let di = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(core.depth_format)
            .extent(vk::Extent3D {
                width: extent.width,
                height: extent.height,
                depth: 1,
            })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        let depth_image = core.device.create_image(&di, None).ctx("depth image")?;
        let req = core.device.get_image_memory_requirements(depth_image);
        let ty = find_memory(core, req.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
        let alloc = vk::MemoryAllocateInfo::default()
            .allocation_size(req.size)
            .memory_type_index(ty);
        let depth_mem = core.device.allocate_memory(&alloc, None).ctx("depth memory")?;
        core.device
            .bind_image_memory(depth_image, depth_mem, 0)
            .ctx("bind depth")?;
        let dv = vk::ImageViewCreateInfo::default()
            .image(depth_image)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(core.depth_format)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::DEPTH,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            });
        let depth_view = core.device.create_image_view(&dv, None).ctx("depth view")?;

        let mut framebuffers = Vec::new();
        let mut render_finished = Vec::new();
        for &v in &views {
            let atts = [v, depth_view];
            let fi = vk::FramebufferCreateInfo::default()
                .render_pass(render_pass)
                .attachments(&atts)
                .width(extent.width)
                .height(extent.height)
                .layers(1);
            framebuffers.push(core.device.create_framebuffer(&fi, None).ctx("framebuffer")?);
            render_finished.push(
                core.device
                    .create_semaphore(&vk::SemaphoreCreateInfo::default(), None)
                    .ctx("semaphore")?,
            );
        }
        Ok(Some(Swap {
            swapchain,
            extent,
            views,
            depth_image,
            depth_mem,
            depth_view,
            framebuffers,
            render_finished,
        }))
    }
}

impl Renderer {
    /// `window` must be a valid `ANativeWindow*` that stays alive as long as `owner` is alive.
    #[allow(clippy::field_reassign_with_default)]
    pub fn new(window: *mut c_void, owner: Box<dyn Any + Send>) -> Res<Self> {
        unsafe {
            let entry = ash::Entry::load().map_err(|e| format!("load libvulkan: {e}"))?;
            let app = vk::ApplicationInfo::default()
                .application_name(c"Minecraft3")
                .api_version(vk::API_VERSION_1_0);
            let iexts = [khr::surface::NAME.as_ptr(), khr::android_surface::NAME.as_ptr()];
            let ici = vk::InstanceCreateInfo::default()
                .application_info(&app)
                .enabled_extension_names(&iexts);
            let instance = entry.create_instance(&ici, None).ctx("create_instance")?;

            let android_loader = khr::android_surface::Instance::new(&entry, &instance);
            let mut sci = vk::AndroidSurfaceCreateInfoKHR::default();
            sci.window = window as *mut _;
            let surface = android_loader
                .create_android_surface(&sci, None)
                .ctx("create_android_surface")?;
            let surface_loader = khr::surface::Instance::new(&entry, &instance);

            // Physical device selection: first device with a graphics+present queue; prefer discrete.
            let mut best: Option<(vk::PhysicalDevice, u32, u32)> = None;
            for pd in instance.enumerate_physical_devices().ctx("enumerate devices")? {
                let props = instance.get_physical_device_properties(pd);
                let qfs = instance.get_physical_device_queue_family_properties(pd);
                for (i, q) in qfs.iter().enumerate() {
                    let present = surface_loader
                        .get_physical_device_surface_support(pd, i as u32, surface)
                        .unwrap_or(false);
                    if q.queue_flags.contains(vk::QueueFlags::GRAPHICS) && present {
                        let score = u32::from(props.device_type == vk::PhysicalDeviceType::DISCRETE_GPU);
                        if best.map_or(true, |b| score > b.2) {
                            best = Some((pd, i as u32, score));
                        }
                        break;
                    }
                }
            }
            let (pdev, qfi, _) = best.ok_or("no Vulkan device with graphics+present queue")?;
            let props = instance.get_physical_device_properties(pdev);
            log::info!(
                "Vulkan device: {:?}, API {}.{}",
                props.device_name_as_c_str().unwrap_or_default(),
                vk::api_version_major(props.api_version),
                vk::api_version_minor(props.api_version)
            );
            let mem_props = instance.get_physical_device_memory_properties(pdev);
            // D32 gives far better depth precision for terrain than D16; fall back if unsupported.
            let depth_format = [vk::Format::D32_SFLOAT, vk::Format::D16_UNORM]
                .into_iter()
                .find(|&f| {
                    instance
                        .get_physical_device_format_properties(pdev, f)
                        .optimal_tiling_features
                        .contains(vk::FormatFeatureFlags::DEPTH_STENCIL_ATTACHMENT)
                })
                .unwrap_or(vk::Format::D16_UNORM);

            let prio = [1.0f32];
            let qci = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(qfi)
                .queue_priorities(&prio)];
            let dexts = [khr::swapchain::NAME.as_ptr()];
            let dci = vk::DeviceCreateInfo::default()
                .queue_create_infos(&qci)
                .enabled_extension_names(&dexts);
            let device = instance.create_device(pdev, &dci, None).ctx("create_device")?;
            let queue = device.get_device_queue(qfi, 0);
            let swapchain_loader = khr::swapchain::Device::new(&instance, &device);

            let core = Core {
                instance,
                device,
                surface_loader,
                swapchain_loader,
                surface,
                pdev,
                mem_props,
                depth_format,
                queue,
            };
            let format = choose_format(&core)?.format;

            // Render pass: color (present) + depth.
            let atts = [
                vk::AttachmentDescription::default()
                    .format(format)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .load_op(vk::AttachmentLoadOp::CLEAR)
                    .store_op(vk::AttachmentStoreOp::STORE)
                    .stencil_load_op(vk::AttachmentLoadOp::DONT_CARE)
                    .stencil_store_op(vk::AttachmentStoreOp::DONT_CARE)
                    .initial_layout(vk::ImageLayout::UNDEFINED)
                    .final_layout(vk::ImageLayout::PRESENT_SRC_KHR),
                vk::AttachmentDescription::default()
                    .format(core.depth_format)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .load_op(vk::AttachmentLoadOp::CLEAR)
                    .store_op(vk::AttachmentStoreOp::DONT_CARE)
                    .stencil_load_op(vk::AttachmentLoadOp::DONT_CARE)
                    .stencil_store_op(vk::AttachmentStoreOp::DONT_CARE)
                    .initial_layout(vk::ImageLayout::UNDEFINED)
                    .final_layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL),
            ];
            let color_ref = [vk::AttachmentReference {
                attachment: 0,
                layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            }];
            let depth_ref = vk::AttachmentReference {
                attachment: 1,
                layout: vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
            };
            let subpasses = [vk::SubpassDescription::default()
                .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
                .color_attachments(&color_ref)
                .depth_stencil_attachment(&depth_ref)];
            let stages = vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT | vk::PipelineStageFlags::EARLY_FRAGMENT_TESTS;
            let deps = [vk::SubpassDependency::default()
                .src_subpass(vk::SUBPASS_EXTERNAL)
                .dst_subpass(0)
                .src_stage_mask(stages)
                .dst_stage_mask(stages)
                .dst_access_mask(
                    vk::AccessFlags::COLOR_ATTACHMENT_WRITE | vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE,
                )];
            let rpi = vk::RenderPassCreateInfo::default()
                .attachments(&atts)
                .subpasses(&subpasses)
                .dependencies(&deps);
            let render_pass = core.device.create_render_pass(&rpi, None).ctx("render pass")?;

            // Pipeline.
            let vs_code = ash::util::read_spv(&mut Cursor::new(
                &include_bytes!(concat!(env!("OUT_DIR"), "/cube.vert.spv"))[..],
            ))
            .map_err(|e| format!("vert spv: {e}"))?;
            let fs_code = ash::util::read_spv(&mut Cursor::new(
                &include_bytes!(concat!(env!("OUT_DIR"), "/cube.frag.spv"))[..],
            ))
            .map_err(|e| format!("frag spv: {e}"))?;
            let vs = core
                .device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&vs_code), None)
                .ctx("vert module")?;
            let fs = core
                .device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&fs_code), None)
                .ctx("frag module")?;
            let shader_stages = [
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::VERTEX)
                    .module(vs)
                    .name(c"main"),
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::FRAGMENT)
                    .module(fs)
                    .name(c"main"),
            ];
            let bindings = [vk::VertexInputBindingDescription {
                binding: 0,
                stride: std::mem::size_of::<Vertex>() as u32,
                input_rate: vk::VertexInputRate::VERTEX,
            }];
            let attrs = [
                vk::VertexInputAttributeDescription {
                    location: 0,
                    binding: 0,
                    format: vk::Format::R32G32B32_SFLOAT,
                    offset: 0,
                },
                vk::VertexInputAttributeDescription {
                    location: 1,
                    binding: 0,
                    format: vk::Format::R32G32B32_SFLOAT,
                    offset: 12,
                },
                vk::VertexInputAttributeDescription {
                    location: 2,
                    binding: 0,
                    format: vk::Format::R32G32_SFLOAT,
                    offset: 24,
                },
            ];
            let vin = vk::PipelineVertexInputStateCreateInfo::default()
                .vertex_binding_descriptions(&bindings)
                .vertex_attribute_descriptions(&attrs);
            let ia = vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);
            let vp = vk::PipelineViewportStateCreateInfo::default()
                .viewport_count(1)
                .scissor_count(1);
            let rs = vk::PipelineRasterizationStateCreateInfo::default()
                .polygon_mode(vk::PolygonMode::FILL)
                .cull_mode(vk::CullModeFlags::BACK)
                .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
                .line_width(1.0);
            // Water (seen from underwater) and the fullscreen sky triangle keep culling off.
            let rs_nocull = rs.cull_mode(vk::CullModeFlags::NONE);
            let ms =
                vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(vk::SampleCountFlags::TYPE_1);
            let ds = vk::PipelineDepthStencilStateCreateInfo::default()
                .depth_test_enable(true)
                .depth_write_enable(true)
                .depth_compare_op(vk::CompareOp::LESS);
            let blend_att =
                [vk::PipelineColorBlendAttachmentState::default().color_write_mask(vk::ColorComponentFlags::RGBA)];
            let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&blend_att);
            let dyn_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
            let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dyn_states);
            let push = [vk::PushConstantRange {
                stage_flags: vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                offset: 0,
                size: PUSH_SIZE,
            }];
            let set_bindings = [
                vk::DescriptorSetLayoutBinding::default()
                    .binding(0)
                    .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::FRAGMENT),
                vk::DescriptorSetLayoutBinding::default()
                    .binding(1)
                    .descriptor_type(vk::DescriptorType::SAMPLER)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::FRAGMENT),
            ];
            let set_layout = core
                .device
                .create_descriptor_set_layout(
                    &vk::DescriptorSetLayoutCreateInfo::default().bindings(&set_bindings),
                    None,
                )
                .ctx("descriptor set layout")?;
            let set_layouts = [set_layout];
            let pipeline_layout = core
                .device
                .create_pipeline_layout(
                    &vk::PipelineLayoutCreateInfo::default()
                        .set_layouts(&set_layouts)
                        .push_constant_ranges(&push),
                    None,
                )
                .ctx("pipeline layout")?;
            // Water: same layout and vertex format, wave vertex shader, alpha blending, no depth writes.
            let wvs_code = ash::util::read_spv(&mut Cursor::new(
                &include_bytes!(concat!(env!("OUT_DIR"), "/water.vert.spv"))[..],
            ))
            .map_err(|e| format!("water vert spv: {e}"))?;
            let wfs_code = ash::util::read_spv(&mut Cursor::new(
                &include_bytes!(concat!(env!("OUT_DIR"), "/water.frag.spv"))[..],
            ))
            .map_err(|e| format!("water frag spv: {e}"))?;
            let wvs = core
                .device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&wvs_code), None)
                .ctx("water vert module")?;
            let wfs = core
                .device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&wfs_code), None)
                .ctx("water frag module")?;
            let water_stages = [
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::VERTEX)
                    .module(wvs)
                    .name(c"main"),
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::FRAGMENT)
                    .module(wfs)
                    .name(c"main"),
            ];
            let ds_water = ds.depth_write_enable(false);
            let water_att = [vk::PipelineColorBlendAttachmentState::default()
                .blend_enable(true)
                .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
                .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
                .color_blend_op(vk::BlendOp::ADD)
                .src_alpha_blend_factor(vk::BlendFactor::ONE)
                .dst_alpha_blend_factor(vk::BlendFactor::ZERO)
                .alpha_blend_op(vk::BlendOp::ADD)
                .color_write_mask(vk::ColorComponentFlags::RGBA)];
            let water_blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&water_att);
            // Sky: fullscreen triangle without vertex buffers, drawn after the opaque terrain; depth is exactly 1.0 and the
            // test is LESS_OR_EQUAL, so early-z rejects every pixel terrain already covers.
            let svs_code = ash::util::read_spv(&mut Cursor::new(
                &include_bytes!(concat!(env!("OUT_DIR"), "/sky.vert.spv"))[..],
            ))
            .map_err(|e| format!("sky vert spv: {e}"))?;
            let sfs_code = ash::util::read_spv(&mut Cursor::new(
                &include_bytes!(concat!(env!("OUT_DIR"), "/sky.frag.spv"))[..],
            ))
            .map_err(|e| format!("sky frag spv: {e}"))?;
            let svs = core
                .device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&svs_code), None)
                .ctx("sky vert module")?;
            let sfs = core
                .device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&sfs_code), None)
                .ctx("sky frag module")?;
            let sky_stages = [
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::VERTEX)
                    .module(svs)
                    .name(c"main"),
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::FRAGMENT)
                    .module(sfs)
                    .name(c"main"),
            ];
            let sky_vin = vk::PipelineVertexInputStateCreateInfo::default();
            let ds_sky = ds
                .depth_write_enable(false)
                .depth_compare_op(vk::CompareOp::LESS_OR_EQUAL);
            let pci = [
                vk::GraphicsPipelineCreateInfo::default()
                    .stages(&shader_stages)
                    .vertex_input_state(&vin)
                    .input_assembly_state(&ia)
                    .viewport_state(&vp)
                    .rasterization_state(&rs)
                    .multisample_state(&ms)
                    .depth_stencil_state(&ds)
                    .color_blend_state(&blend)
                    .dynamic_state(&dynamic)
                    .layout(pipeline_layout)
                    .render_pass(render_pass)
                    .subpass(0),
                vk::GraphicsPipelineCreateInfo::default()
                    .stages(&water_stages)
                    .vertex_input_state(&vin)
                    .input_assembly_state(&ia)
                    .viewport_state(&vp)
                    .rasterization_state(&rs_nocull)
                    .multisample_state(&ms)
                    .depth_stencil_state(&ds_water)
                    .color_blend_state(&water_blend)
                    .dynamic_state(&dynamic)
                    .layout(pipeline_layout)
                    .render_pass(render_pass)
                    .subpass(0),
                vk::GraphicsPipelineCreateInfo::default()
                    .stages(&sky_stages)
                    .vertex_input_state(&sky_vin)
                    .input_assembly_state(&ia)
                    .viewport_state(&vp)
                    .rasterization_state(&rs_nocull)
                    .multisample_state(&ms)
                    .depth_stencil_state(&ds_sky)
                    .color_blend_state(&blend)
                    .dynamic_state(&dynamic)
                    .layout(pipeline_layout)
                    .render_pass(render_pass)
                    .subpass(0),
            ];
            let pipelines = core
                .device
                .create_graphics_pipelines(vk::PipelineCache::null(), &pci, None)
                .map_err(|(_, e)| format!("create_graphics_pipelines: {e:?}"))?;
            let (pipeline, water_pipeline, sky_pipeline) = (pipelines[0], pipelines[1], pipelines[2]);
            for m in [vs, fs, wvs, wfs, svs, sfs] {
                core.device.destroy_shader_module(m, None);
            }

            // Commands + sync.
            let cmd_pool = core
                .device
                .create_command_pool(
                    &vk::CommandPoolCreateInfo::default()
                        .queue_family_index(qfi)
                        .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                    None,
                )
                .ctx("command pool")?;
            let cmd_bufs = core
                .device
                .allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(cmd_pool)
                        .level(vk::CommandBufferLevel::PRIMARY)
                        .command_buffer_count(FRAMES as u32),
                )
                .ctx("command buffers")?;
            // Ground texture atlas: upload once, bind as a sampled image + sampler.
            let (tex_image, tex_mem, tex_view) = create_atlas(&core, cmd_pool)?;
            let sampler = core
                .device
                .create_sampler(
                    &vk::SamplerCreateInfo::default()
                        .mag_filter(vk::Filter::NEAREST)
                        .min_filter(vk::Filter::LINEAR)
                        .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                        .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                        .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE),
                    None,
                )
                .ctx("sampler")?;
            let pool_sizes = [
                vk::DescriptorPoolSize {
                    ty: vk::DescriptorType::SAMPLED_IMAGE,
                    descriptor_count: 1,
                },
                vk::DescriptorPoolSize {
                    ty: vk::DescriptorType::SAMPLER,
                    descriptor_count: 1,
                },
            ];
            let desc_pool = core
                .device
                .create_descriptor_pool(
                    &vk::DescriptorPoolCreateInfo::default()
                        .max_sets(1)
                        .pool_sizes(&pool_sizes),
                    None,
                )
                .ctx("descriptor pool")?;
            let desc_set = core
                .device
                .allocate_descriptor_sets(
                    &vk::DescriptorSetAllocateInfo::default()
                        .descriptor_pool(desc_pool)
                        .set_layouts(&set_layouts),
                )
                .ctx("descriptor set")?[0];
            let image_info = [vk::DescriptorImageInfo {
                sampler: vk::Sampler::null(),
                image_view: tex_view,
                image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            }];
            let sampler_info = [vk::DescriptorImageInfo {
                sampler,
                image_view: vk::ImageView::null(),
                image_layout: vk::ImageLayout::UNDEFINED,
            }];
            core.device.update_descriptor_sets(
                &[
                    vk::WriteDescriptorSet::default()
                        .dst_set(desc_set)
                        .dst_binding(0)
                        .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
                        .image_info(&image_info),
                    vk::WriteDescriptorSet::default()
                        .dst_set(desc_set)
                        .dst_binding(1)
                        .descriptor_type(vk::DescriptorType::SAMPLER)
                        .image_info(&sampler_info),
                ],
                &[],
            );
            let mut image_available = Vec::new();
            let mut in_flight = Vec::new();
            for _ in 0..FRAMES {
                image_available.push(
                    core.device
                        .create_semaphore(&vk::SemaphoreCreateInfo::default(), None)
                        .ctx("semaphore")?,
                );
                in_flight.push(
                    core.device
                        .create_fence(
                            &vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED),
                            None,
                        )
                        .ctx("fence")?,
                );
            }

            let valid_bits = core
                .instance
                .get_physical_device_queue_family_properties(core.pdev)
                .get(qfi as usize)
                .map_or(0, |q| q.timestamp_valid_bits);
            let period_ns = core
                .instance
                .get_physical_device_properties(core.pdev)
                .limits
                .timestamp_period;
            let (ts_pool, ts_mask, ts_ms_per_tick) = if valid_bits > 0 && period_ns > 0.0 {
                let ci = vk::QueryPoolCreateInfo::default()
                    .query_type(vk::QueryType::TIMESTAMP)
                    .query_count(FRAMES as u32 * 4);
                match core.device.create_query_pool(&ci, None) {
                    Ok(p) => {
                        let mask = if valid_bits >= 64 {
                            u64::MAX
                        } else {
                            (1u64 << valid_bits) - 1
                        };
                        (p, mask, period_ns / 1.0e6)
                    }
                    Err(_) => (vk::QueryPool::null(), 0, 0.0),
                }
            } else {
                (vk::QueryPool::null(), 0, 0.0)
            };

            let swap = create_swap(&core, format, render_pass, vk::SwapchainKHR::null())?;
            Ok(Self {
                _entry: entry,
                core,
                _window_owner: owner,
                format,
                render_pass,
                pipeline_layout,
                water_pipeline,
                sky_pipeline,
                start: Instant::now(),
                pipeline,
                cmd_pool,
                cmd_bufs,
                image_available,
                in_flight,
                tex_image,
                tex_mem,
                tex_view,
                sampler,
                set_layout,
                desc_pool,
                desc_set,
                meshes: Vec::new(),
                free_slots: Vec::new(),
                retired: Vec::new(),
                swap,
                needs_recreate: false,
                frame: 0,
                ts_pool,
                ts_ms_per_tick,
                ts_mask,
                ts_written: [false; FRAMES],
                gpu_ms: [0.0; 3],
                debug_bits: 0,
            })
        }
    }

    pub fn mark_resized(&mut self) {
        self.needs_recreate = true;
    }

    /// Smoothed GPU milliseconds per pass (opaque, sky, water); all zero when timestamps are unsupported.
    pub fn gpu_ms(&self) -> [f32; 3] {
        self.gpu_ms
    }

    /// Profiling switches that turn expensive shader parts off (0 = normal rendering).
    pub fn set_debug_bits(&mut self, bits: u32) {
        self.debug_bits = bits;
    }

    pub fn aspect(&self) -> f32 {
        self.swap
            .as_ref()
            .map_or(1.0, |s| s.extent.width as f32 / s.extent.height.max(1) as f32)
    }

    fn recreate(&mut self) -> Res<()> {
        unsafe { self.core.device.device_wait_idle().ctx("wait idle")? };
        let old = self.swap.take();
        let old_sc = old.as_ref().map_or(vk::SwapchainKHR::null(), |s| s.swapchain);
        if let Some(o) = &old {
            destroy_swap_parts(&self.core, o);
        }
        let res = create_swap(&self.core, self.format, self.render_pass, old_sc);
        if old_sc != vk::SwapchainKHR::null() {
            unsafe { self.core.swapchain_loader.destroy_swapchain(old_sc, None) };
        }
        self.swap = res?;
        self.needs_recreate = false;
        Ok(())
    }

    /// Stores a mesh (vertices then u32 indices in a single buffer) and returns its handle.
    fn upload_mesh(&mut self, verts: &[Vertex], indices: &[u32], water: &[u32]) -> Res<MeshId> {
        let (vb, ib, wb) = (
            std::mem::size_of_val(verts),
            std::mem::size_of_val(indices),
            std::mem::size_of_val(water),
        );
        let mut bytes: Vec<u8> = Vec::with_capacity(vb + ib + wb);
        // SAFETY: Vertex is repr(C) with six f32 and no padding; u32 is plain data.
        unsafe {
            bytes.extend_from_slice(std::slice::from_raw_parts(verts.as_ptr() as *const u8, vb));
            bytes.extend_from_slice(std::slice::from_raw_parts(indices.as_ptr() as *const u8, ib));
            bytes.extend_from_slice(std::slice::from_raw_parts(water.as_ptr() as *const u8, wb));
        }
        let usage = vk::BufferUsageFlags::VERTEX_BUFFER | vk::BufferUsageFlags::INDEX_BUFFER;
        let (buf, mem) = make_buffer(&self.core, &bytes, usage)?;
        let slot = MeshSlot {
            buf,
            mem,
            index_offset: vb as u64,
            index_count: indices.len() as u32,
            water_offset: (vb + ib) as u64,
            water_count: water.len() as u32,
        };
        let i = match self.free_slots.pop() {
            Some(i) => {
                self.meshes[i] = Some(slot);
                i
            }
            None => {
                self.meshes.push(Some(slot));
                self.meshes.len() - 1
            }
        };
        Ok(MeshId(i))
    }

    /// Queues a mesh for destruction; it is freed after the in-flight frames are done with it.
    fn retire_mesh(&mut self, id: MeshId) {
        if let Some(slot) = self.meshes.get_mut(id.0).and_then(|s| s.take()) {
            self.retired.push((FRAMES as u8 + 1, slot));
            self.free_slots.push(id.0);
        }
    }

    /// Draws one frame: each entry is a mesh and the world-space origin it is translated by.
    pub fn render(&mut self, view_proj: Mat4, draws: &[(MeshId, Vec3)]) -> Res<()> {
        if self.swap.is_none() || self.needs_recreate {
            self.recreate()?;
            if self.swap.is_none() {
                return Ok(());
            }
        }
        let fi = self.frame;
        let dev = &self.core.device;
        unsafe {
            dev.wait_for_fences(&[self.in_flight[fi]], true, u64::MAX)
                .ctx("wait fence")?;
            reap(&self.core, &mut self.retired);
            // The frame that last used this slot has finished, so its timestamps can be read.
            if self.ts_mask != 0 && self.ts_written[fi] {
                let mut t = [0u64; 4];
                if dev
                    .get_query_pool_results(self.ts_pool, (fi * 4) as u32, &mut t, vk::QueryResultFlags::TYPE_64)
                    .is_ok()
                {
                    let ms = |a: usize, b: usize| (t[b].wrapping_sub(t[a]) & self.ts_mask) as f32 * self.ts_ms_per_tick;
                    let new = [ms(0, 1), ms(1, 2), ms(2, 3)];
                    for (old, n) in self.gpu_ms.iter_mut().zip(new) {
                        *old = *old * 0.9 + n * 0.1;
                    }
                }
            }
            let swap = self.swap.as_ref().ok_or("no swapchain")?;
            let (idx, suboptimal) = match self.core.swapchain_loader.acquire_next_image(
                swap.swapchain,
                u64::MAX,
                self.image_available[fi],
                vk::Fence::null(),
            ) {
                Ok(r) => r,
                Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                    self.needs_recreate = true;
                    return Ok(());
                }
                Err(e) => return Err(format!("acquire_next_image: {e:?}")),
            };
            dev.reset_fences(&[self.in_flight[fi]]).ctx("reset fence")?;

            let cb = self.cmd_bufs[fi];
            dev.reset_command_buffer(cb, vk::CommandBufferResetFlags::empty())
                .ctx("reset cb")?;
            dev.begin_command_buffer(
                cb,
                &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )
            .ctx("begin cb")?;
            let stamp = |stage: vk::PipelineStageFlags, q: u32| {
                if self.ts_mask != 0 {
                    dev.cmd_write_timestamp(cb, stage, self.ts_pool, (fi * 4) as u32 + q);
                }
            };
            if self.ts_mask != 0 {
                dev.cmd_reset_query_pool(cb, self.ts_pool, (fi * 4) as u32, 4);
            }
            stamp(vk::PipelineStageFlags::TOP_OF_PIPE, 0);
            let clear = [
                vk::ClearValue {
                    color: vk::ClearColorValue {
                        float32: [0.45, 0.65, 0.90, 1.0],
                    },
                },
                vk::ClearValue {
                    depth_stencil: vk::ClearDepthStencilValue { depth: 1.0, stencil: 0 },
                },
            ];
            let rp = vk::RenderPassBeginInfo::default()
                .render_pass(self.render_pass)
                .framebuffer(swap.framebuffers[idx as usize])
                .render_area(vk::Rect2D {
                    offset: vk::Offset2D { x: 0, y: 0 },
                    extent: swap.extent,
                })
                .clear_values(&clear);
            dev.cmd_begin_render_pass(cb, &rp, vk::SubpassContents::INLINE);
            dev.cmd_bind_pipeline(cb, vk::PipelineBindPoint::GRAPHICS, self.pipeline);
            dev.cmd_bind_descriptor_sets(
                cb,
                vk::PipelineBindPoint::GRAPHICS,
                self.pipeline_layout,
                0,
                &[self.desc_set],
                &[],
            );
            dev.cmd_set_viewport(
                cb,
                0,
                &[vk::Viewport {
                    x: 0.0,
                    y: 0.0,
                    width: swap.extent.width as f32,
                    height: swap.extent.height as f32,
                    min_depth: 0.0,
                    max_depth: 1.0,
                }],
            );
            dev.cmd_set_scissor(
                cb,
                0,
                &[vk::Rect2D {
                    offset: vk::Offset2D { x: 0, y: 0 },
                    extent: swap.extent,
                }],
            );
            let time = self.start.elapsed().as_secs_f32();
            // Eye position: the centre of the near plane, pulled back by the near distance.
            let inv_vp = view_proj.inverse();
            let near_pt = inv_vp.project_point3(Vec3::ZERO);
            let far_pt = inv_vp.project_point3(Vec3::new(0.0, 0.0, 1.0));
            let cam = near_pt - (far_pt - near_pt).normalize_or_zero() * NEAR;
            let sun = sky::sun_dir(time);
            let frame_sky = FrameSky {
                cam,
                time,
                sun: sun.extend(sky::CLOUD_COVER),
                debug: self.debug_bits as f32,
            };
            let opaque_n = if self.debug_bits & 512 != 0 { 0 } else { draws.len() };
            for &(id, origin) in draws.iter().take(opaque_n) {
                let Some(Some(m)) = self.meshes.get(id.0) else {
                    continue;
                };
                if m.index_count == 0 {
                    continue;
                }
                dev.cmd_bind_vertex_buffers(cb, 0, &[m.buf], &[0]);
                dev.cmd_bind_index_buffer(cb, m.buf, m.index_offset, vk::IndexType::UINT32);
                push_draw_constants(
                    dev,
                    cb,
                    self.pipeline_layout,
                    view_proj * Mat4::from_translation(origin),
                    origin,
                    frame_sky,
                );
                dev.cmd_draw_indexed(cb, m.index_count, 1, 0, 0, 0);
            }
            stamp(vk::PipelineStageFlags::BOTTOM_OF_PIPE, 1);
            // Sky and clouds fill what the terrain left empty.
            if self.debug_bits & 128 == 0 {
                dev.cmd_bind_pipeline(cb, vk::PipelineBindPoint::GRAPHICS, self.sky_pipeline);
                push_draw_constants(dev, cb, self.pipeline_layout, inv_vp, Vec3::ZERO, frame_sky);
                dev.cmd_draw(cb, 3, 1, 0, 0);
            }
            stamp(vk::PipelineStageFlags::BOTTOM_OF_PIPE, 2);
            // Translucent water last, over everything opaque, far to near for correct blending.
            dev.cmd_bind_pipeline(cb, vk::PipelineBindPoint::GRAPHICS, self.water_pipeline);
            let water_n = if self.debug_bits & 256 != 0 { 0 } else { draws.len() };
            for &(id, origin) in draws.iter().rev().take(water_n) {
                let Some(Some(m)) = self.meshes.get(id.0) else {
                    continue;
                };
                if m.water_count == 0 {
                    continue;
                }
                dev.cmd_bind_vertex_buffers(cb, 0, &[m.buf], &[0]);
                dev.cmd_bind_index_buffer(cb, m.buf, m.water_offset, vk::IndexType::UINT32);
                push_draw_constants(
                    dev,
                    cb,
                    self.pipeline_layout,
                    view_proj * Mat4::from_translation(origin),
                    origin,
                    frame_sky,
                );
                dev.cmd_draw_indexed(cb, m.water_count, 1, 0, 0, 0);
            }
            stamp(vk::PipelineStageFlags::BOTTOM_OF_PIPE, 3);
            dev.cmd_end_render_pass(cb);
            dev.end_command_buffer(cb).ctx("end cb")?;

            let wait = [self.image_available[fi]];
            let wait_stage = [vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT];
            let signal = [swap.render_finished[idx as usize]];
            let cbs = [cb];
            let submit = vk::SubmitInfo::default()
                .wait_semaphores(&wait)
                .wait_dst_stage_mask(&wait_stage)
                .command_buffers(&cbs)
                .signal_semaphores(&signal);
            dev.queue_submit(self.core.queue, &[submit], self.in_flight[fi])
                .ctx("queue_submit")?;
            self.ts_written[fi] = self.ts_mask != 0;

            let sc = [swap.swapchain];
            let idxs = [idx];
            let present = vk::PresentInfoKHR::default()
                .wait_semaphores(&signal)
                .swapchains(&sc)
                .image_indices(&idxs);
            match self.core.swapchain_loader.queue_present(self.core.queue, &present) {
                Ok(sub) => {
                    if sub || suboptimal {
                        self.needs_recreate = true;
                    }
                }
                Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => self.needs_recreate = true,
                Err(e) => return Err(format!("queue_present: {e:?}")),
            }
        }
        self.frame = (fi + 1) % FRAMES;
        Ok(())
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            let _ = self.core.device.device_wait_idle();
            if let Some(s) = self.swap.take() {
                destroy_swap_parts(&self.core, &s);
                self.core.swapchain_loader.destroy_swapchain(s.swapchain, None);
            }
            for &s in &self.image_available {
                self.core.device.destroy_semaphore(s, None);
            }
            for &f in &self.in_flight {
                self.core.device.destroy_fence(f, None);
            }
            if self.ts_pool != vk::QueryPool::null() {
                self.core.device.destroy_query_pool(self.ts_pool, None);
            }
            self.core.device.destroy_command_pool(self.cmd_pool, None);
            for slot in self.meshes.drain(..).flatten() {
                destroy_slot(&self.core, slot);
            }
            for (_, slot) in self.retired.drain(..) {
                destroy_slot(&self.core, slot);
            }
            self.core.device.destroy_pipeline(self.pipeline, None);
            self.core.device.destroy_pipeline(self.water_pipeline, None);
            self.core.device.destroy_pipeline(self.sky_pipeline, None);
            self.core.device.destroy_pipeline_layout(self.pipeline_layout, None);
            self.core.device.destroy_descriptor_pool(self.desc_pool, None);
            self.core.device.destroy_descriptor_set_layout(self.set_layout, None);
            self.core.device.destroy_sampler(self.sampler, None);
            self.core.device.destroy_image_view(self.tex_view, None);
            self.core.device.destroy_image(self.tex_image, None);
            self.core.device.free_memory(self.tex_mem, None);
            self.core.device.destroy_render_pass(self.render_pass, None);
            self.core.device.destroy_device(None);
            self.core.surface_loader.destroy_surface(self.core.surface, None);
            self.core.instance.destroy_instance(None);
        }
    }
}

impl crate::world::MeshSink for Renderer {
    fn upload(&mut self, verts: &[Vertex], indices: &[u32], water: &[u32]) -> Result<MeshId, String> {
        self.upload_mesh(verts, indices, water)
    }

    fn retire(&mut self, id: MeshId) {
        self.retire_mesh(id);
    }
}
