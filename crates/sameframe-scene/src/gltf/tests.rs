use serde_json::{Value, json};

use super::*;
use crate::material::Surface;

/// Little-endian bytes of `f32`s.
fn floats(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// A GLB file holding `doc` and the binary chunk `bin`.
fn glb(doc: &Value, bin: &[u8]) -> Vec<u8> {
    let mut json = serde_json::to_vec(doc).expect("json");
    while json.len() % 4 != 0 {
        json.push(b' ');
    }
    let mut bin = bin.to_vec();
    while bin.len() % 4 != 0 {
        bin.push(0);
    }
    let total = 12 + 8 + json.len() + 8 + bin.len();
    let mut out = Vec::new();
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&u32::try_from(total).expect("small").to_le_bytes());
    out.extend_from_slice(&u32::try_from(json.len()).expect("small").to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&json);
    out.extend_from_slice(&u32::try_from(bin.len()).expect("small").to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&bin);
    out
}

fn parse(bytes: &[u8]) -> Result<GltfModel, GltfError> {
    GltfModel::from_bytes(bytes, Path::new("test.gltf"), |uri| {
        Err(GltfError::Io(
            uri.into(),
            std::io::ErrorKind::NotFound.into(),
        ))
    })
}

/// One triangle in the xy-plane with normals along +z and texture
/// coordinates, as a buffer, plus the accessors and views describing it.
/// Returns (buffer bytes, bufferViews, accessors).
fn triangle_data() -> (Vec<u8>, Value, Value) {
    let mut bin = floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]); // 36
    bin.extend(floats(&[0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0])); // 36
    bin.extend(floats(&[0.0, 0.0, 1.0, 0.0, 0.0, 0.25])); // 24
    bin.extend([0u16, 1, 2].iter().flat_map(|i| i.to_le_bytes())); // 6
    let views = json!([
        { "buffer": 0, "byteOffset": 0, "byteLength": 36 },
        { "buffer": 0, "byteOffset": 36, "byteLength": 36 },
        { "buffer": 0, "byteOffset": 72, "byteLength": 24 },
        { "buffer": 0, "byteOffset": 96, "byteLength": 6 }
    ]);
    let accessors = json!([
        { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
          "min": [0, 0, 0], "max": [1, 1, 0] },
        { "bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC3" },
        { "bufferView": 2, "componentType": 5126, "count": 3, "type": "VEC2" },
        { "bufferView": 3, "componentType": 5123, "count": 3, "type": "SCALAR" }
    ]);
    (bin, views, accessors)
}

/// A document with the triangle under `nodes`, using `materials`.
fn document(
    nodes: &Value,
    materials: &Value,
    bin_len: usize,
    views: &Value,
    accessors: &Value,
) -> Value {
    json!({
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": nodes,
        "meshes": [{ "primitives": [{
            "attributes": { "POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2 },
            "indices": 3, "material": 0 }] }],
        "materials": materials,
        "buffers": [{ "byteLength": bin_len }],
        "bufferViews": views,
        "accessors": accessors
    })
}

fn plain_material() -> Value {
    json!([{ "name": "grey", "pbrMetallicRoughness": {
        "baseColorFactor": [0.5, 0.5, 0.5, 1.0], "metallicFactor": 0.0 } }])
}

#[test]
fn transforms_compose_from_parent_to_child() {
    let (bin, views, accessors) = triangle_data();
    // Parent moves by (10, 0, 0); the child turns a quarter about y, taking
    // +x to −z, and doubles the size.
    let h = std::f32::consts::FRAC_1_SQRT_2;
    let nodes = json!([
        { "translation": [10, 0, 0], "children": [1] },
        { "rotation": [0, h, 0, h], "scale": [2, 2, 2], "mesh": 0 }
    ]);
    let doc = document(&nodes, &plain_material(), bin.len(), &views, &accessors);
    let m = parse(&glb(&doc, &bin)).expect("loads");
    assert_eq!(m.triangles.len(), 1);
    let t = m.triangles[0];
    let close = |a: Vec3, b: Vec3| (a - b).length() < 1e-5;
    assert!(close(t.v0, Vec3::new(10.0, 0.0, 0.0)), "{:?}", t.v0);
    assert!(close(t.v1, Vec3::new(10.0, 0.0, -2.0)), "{:?}", t.v1);
    assert!(close(t.v2, Vec3::new(10.0, 2.0, 0.0)), "{:?}", t.v2);
    // The normal turns with the triangle, from +z to +x.
    assert!(close(m.shading_normals[0][0], Vec3::new(1.0, 0.0, 0.0)));
    assert!(close(t.normal(), Vec3::new(1.0, 0.0, 0.0)));
    // v is flipped to OBJ's convention.
    assert_eq!(m.uvs[0], [[0.0, 1.0], [1.0, 1.0], [0.0, 0.75]]);
    assert_eq!(m.materials[0].albedo, Vec3::new(0.5, 0.5, 0.5));
}

#[test]
fn glb_and_embedded_gltf_give_the_same_model() {
    let (bin, views, accessors) = triangle_data();
    let nodes = json!([{ "mesh": 0, "matrix": [1,0,0,0, 0,1,0,0, 0,0,1,0, 1,2,3,1] }]);
    let mut doc = document(&nodes, &plain_material(), bin.len(), &views, &accessors);
    let from_glb = parse(&glb(&doc, &bin)).expect("glb");
    doc["buffers"][0]["uri"] = json!(format!(
        "data:application/octet-stream;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&bin)
    ));
    let from_json = parse(&serde_json::to_vec(&doc).expect("json")).expect("gltf");
    assert_eq!(from_glb, from_json);
    assert_eq!(from_glb.triangles[0].v0, Vec3::new(1.0, 2.0, 3.0));
}

#[test]
fn a_mirroring_transform_keeps_triangles_facing_out() {
    let (bin, views, accessors) = triangle_data();
    let nodes = json!([{ "mesh": 0, "scale": [1, 1, -1] }]);
    let doc = document(&nodes, &plain_material(), bin.len(), &views, &accessors);
    let m = parse(&glb(&doc, &bin)).expect("loads");
    // Mirrored in z, the face that looked along +z now looks along −z, and
    // so does its normal; the winding was swapped to match.
    assert_eq!(m.triangles[0].normal(), Vec3::new(0.0, 0.0, -1.0));
    assert_eq!(m.shading_normals[0][0], Vec3::new(0.0, 0.0, -1.0));
}

#[test]
fn materials_map_to_surfaces() {
    let (bin, views, accessors) = triangle_data();
    let nodes = json!([{ "mesh": 0 }]);
    let materials = json!([
        { "name": "gold", "pbrMetallicRoughness": {
            "baseColorFactor": [1.0, 0.8, 0.3, 1.0], "metallicFactor": 1.0, "roughnessFactor": 0.25 } },
        { "name": "water", "extensions": {
            "KHR_materials_transmission": { "transmissionFactor": 1.0 },
            "KHR_materials_ior": { "ior": 1.33 } },
          "pbrMetallicRoughness": { "metallicFactor": 0.0, "roughnessFactor": 0.0 } },
        { "name": "lamp", "emissiveFactor": [1.0, 0.5, 0.25],
          "extensions": { "KHR_materials_emissive_strength": { "emissiveStrength": 4.0 } },
          "pbrMetallicRoughness": { "metallicFactor": 0.0 } }
    ]);
    let mut doc = document(&nodes, &materials, bin.len(), &views, &accessors);
    doc["extensionsUsed"] = json!([
        "KHR_materials_transmission",
        "KHR_materials_ior",
        "KHR_materials_emissive_strength"
    ]);
    let m = parse(&glb(&doc, &bin)).expect("loads");
    assert_eq!(m.material_names, ["gold", "water", "lamp"]);
    assert_eq!(m.materials[0].surface, Surface::Glossy { roughness: 0.25 });
    assert_eq!(m.materials[0].albedo, Vec3::new(1.0, 0.8, 0.3));
    assert_eq!(
        m.materials[1].surface,
        Surface::Glass {
            roughness: 0.0,
            ior: 1.33
        }
    );
    assert_eq!(m.materials[2].emission, Vec3::new(4.0, 2.0, 1.0));
    assert!(
        m.warnings
            .iter()
            .any(|w| w.contains("non-metals are diffuse"))
    );
}

/// A 2×1 RGBA PNG: an opaque texel and one with alpha 64.
fn two_texel_png() -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, 2, 1);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().expect("header");
        w.write_image_data(&[255, 0, 0, 255, 0, 255, 0, 64])
            .expect("data");
    }
    out
}

#[test]
fn masked_textures_become_cut_outs_at_their_cutoff() {
    let (mut bin, mut views, accessors) = triangle_data();
    let png = two_texel_png();
    let offset = bin.len();
    bin.extend(&png);
    views
        .as_array_mut()
        .expect("array")
        .push(json!({ "buffer": 0, "byteOffset": offset, "byteLength": png.len() }));
    let nodes = json!([{ "mesh": 0 }]);
    // Alpha 64/255 × factor 0.5 ≈ 0.125 is under the cutoff 0.25 only once
    // the factor is taken into account: the threshold on the texture's own
    // alpha is 0.25 / 0.5 = 0.5.
    let materials = json!([{ "name": "leaf", "alphaMode": "MASK", "alphaCutoff": 0.25,
        "pbrMetallicRoughness": { "baseColorFactor": [1, 1, 1, 0.5],
            "baseColorTexture": { "index": 0 }, "metallicFactor": 0.0 } }]);
    let mut doc = document(&nodes, &materials, bin.len(), &views, &accessors);
    doc["images"] = json!([{ "bufferView": 4, "mimeType": "image/png" }]);
    doc["textures"] = json!([{ "source": 0 }]);
    doc["buffers"][0]["byteLength"] = json!(bin.len());
    let m = parse(&glb(&doc, &bin)).expect("loads");
    assert_eq!(m.textures.len(), 1);
    assert_eq!(m.textures[0].image.texels[1], [0, 255, 0, 64]);
    let leaf = m.materials[0];
    assert_eq!(
        (leaf.albedo_texture, leaf.cutout_texture),
        (Some(0), Some(0))
    );
    assert_eq!(leaf.cutout_threshold, 0.5);
}

#[test]
fn what_cannot_be_honoured_is_refused() {
    let (bin, views, accessors) = triangle_data();
    let nodes = json!([{ "mesh": 0 }]);
    let base = document(&nodes, &plain_material(), bin.len(), &views, &accessors);

    let mut points = base.clone();
    points["meshes"][0]["primitives"][0]["mode"] = json!(0);
    let e = parse(&glb(&points, &bin)).expect_err("points").to_string();
    assert!(e.contains("only triangles"), "{e}");

    let mut required = base.clone();
    required["extensionsUsed"] = json!(["EXT_made_up"]);
    required["extensionsRequired"] = json!(["EXT_made_up"]);
    assert!(parse(&glb(&required, &bin)).is_err());

    let mut second_set = base.clone();
    second_set["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"] =
        json!({ "index": 0, "texCoord": 1 });
    second_set["textures"] = json!([{ "source": 0 }]);
    second_set["images"] = json!([{ "uri": "missing.png" }]);
    let e = parse(&glb(&second_set, &bin))
        .expect_err("set 1")
        .to_string();
    assert!(
        e.contains("texture coordinate set 1") || e.contains("missing.png"),
        "{e}"
    );

    let mut no_uvs = base;
    no_uvs["meshes"][0]["primitives"][0]["attributes"] = json!({ "POSITION": 0 });
    no_uvs["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"] = json!({ "index": 0 });
    no_uvs["textures"] = json!([{ "source": 0 }]);
    let png = two_texel_png();
    no_uvs["images"] = json!([{ "uri": format!("data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&png)) }]);
    let e = parse(&glb(&no_uvs, &bin)).expect_err("no uvs").to_string();
    assert!(e.contains("no texture coordinates"), "{e}");
}

#[test]
fn primitives_without_a_material_get_the_specification_default() {
    let (bin, views, accessors) = triangle_data();
    let nodes = json!([{ "mesh": 0 }]);
    let mut doc = document(&nodes, &plain_material(), bin.len(), &views, &accessors);
    doc["meshes"][0]["primitives"][0]
        .as_object_mut()
        .expect("object")
        .remove("material");
    let m = parse(&glb(&doc, &bin)).expect("loads");
    assert_eq!(m.material_names, ["grey", "(default)"]);
    assert_eq!(m.triangles[0].material, 1);
    assert_eq!(m.materials[1].surface, Surface::Glossy { roughness: 1.0 });
}

#[test]
fn percent_escapes_in_uris_are_decoded() {
    assert_eq!(
        percent_decode("textures/leaf%20mask.png"),
        PathBuf::from("textures/leaf mask.png")
    );
    assert_eq!(percent_decode("100%"), PathBuf::from("100%"));
    assert_eq!(percent_decode("a%zzb"), PathBuf::from("a%zzb"));
}

#[test]
fn loading_does_not_depend_on_thread_count() {
    let (bin, views, accessors) = triangle_data();
    let nodes = json!([{ "mesh": 0 }, { "mesh": 0, "translation": [0, 0, 1] }]);
    let mut doc = document(&nodes, &plain_material(), bin.len(), &views, &accessors);
    doc["scenes"] = json!([{ "nodes": [0, 1] }]);
    let bytes = glb(&doc, &bin);
    let at = |threads: usize| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .expect("pool")
            .install(|| parse(&bytes).expect("loads"))
    };
    let one = at(1);
    assert_eq!(one.triangles.len(), 2);
    assert_eq!(at(8), one);
}
