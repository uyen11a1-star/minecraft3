//! Compiles GLSL shaders in `shaders/` to SPIR-V at build time (pure Rust, via naga),
//! so neither the CI nor the user's phone needs glslc.
use naga::back::spv;
use naga::front::glsl;
use naga::valid::{Capabilities, ValidationFlags, Validator};
use naga::ShaderStage;
use std::{env, fs, path::Path};

fn main() {
    let out = env::var("OUT_DIR").expect("OUT_DIR");
    println!("cargo:rerun-if-changed=shaders");
    for (name, stage) in [
        ("cube.vert", ShaderStage::Vertex),
        ("cube.frag", ShaderStage::Fragment),
        ("water.vert", ShaderStage::Vertex),
        ("water.frag", ShaderStage::Fragment),
    ] {
        let path = Path::new("shaders").join(name);
        let src = fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path:?}: {e}"));
        let module = glsl::Frontend::default()
            .parse(&glsl::Options::from(stage), &src)
            .unwrap_or_else(|e| panic!("GLSL parse error in {name}: {e:?}"));
        let info = Validator::new(ValidationFlags::all(), Capabilities::PUSH_CONSTANT)
            .validate(&module)
            .unwrap_or_else(|e| panic!("shader validation error in {name}: {e:?}"));
        // Empty flags: do NOT let naga flip Y; the projection matrix already handles Vulkan's Y.
        let options = spv::Options {
            flags: spv::WriterFlags::empty(),
            ..Default::default()
        };
        let words = spv::write_vec(&module, &info, &options, None)
            .unwrap_or_else(|e| panic!("SPIR-V write error in {name}: {e:?}"));
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        fs::write(Path::new(&out).join(format!("{name}.spv")), bytes).expect("write spv");
    }
}
