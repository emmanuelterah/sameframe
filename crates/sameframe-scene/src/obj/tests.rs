use super::*;

fn parse(obj: &str, mtl: &str) -> Result<ObjModel, ObjError> {
    let mtl = mtl.to_owned();
    ObjModel::parse(obj, Path::new("test.obj"), move |name| {
        Ok((PathBuf::from(name), mtl.clone()))
    })
}

fn parse_ok(obj: &str) -> ObjModel {
    parse(obj, "").expect("valid OBJ")
}

const QUAD: &str = "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\n";

#[test]
fn a_quad_becomes_a_fan_of_two_triangles() {
    let m = parse_ok(&format!("{QUAD}f 1 2 3 4\n"));
    assert_eq!(m.triangles.len(), 2);
    assert_eq!(m.triangles[0].v2, Vec3::new(1.0, 1.0, 0.0));
    assert_eq!(m.triangles[1].v1, Vec3::new(1.0, 1.0, 0.0));
    assert!(
        m.shading_normals.is_empty(),
        "no normals and no smoothing: flat"
    );
    assert_eq!(m.material_names, ["(default)"]);
}

#[test]
fn every_corner_form_and_negative_indices() {
    let head = format!("{QUAD}vt 0 0\nvt 1 0\nvn 0 0 1\n");
    let m = parse_ok(&format!(
        "{head}f 1 2 3\nf 1/1 2/2 3/1\nf 1//1 2//1 3//1\nf -4/-2/1 -3/2/-1 -2/1/1\n"
    ));
    assert_eq!(m.triangles.len(), 4);
    assert_eq!(m.triangles[3].v0, Vec3::new(0.0, 0.0, 0.0));
    assert_eq!(m.shading_normals[2], [Vec3::new(0.0, 0.0, 1.0); 3]);
    assert_eq!(m.uvs[0], [[0.0; 2]; 3], "a face without vt gets zeros");
    assert_eq!(m.uvs[1], [[0.0, 0.0], [1.0, 0.0], [0.0, 0.0]]);
    assert_eq!(m.uvs[3], [[0.0, 0.0], [1.0, 0.0], [0.0, 0.0]]);
    for (face, what) in [
        ("f 1 2/1 3/1", "texture coordinates"),
        ("f 1//1 2 3//1", "normals"),
    ] {
        let e = parse(&format!("{head}{face}\n"), "")
            .expect_err(face)
            .to_string();
        assert!(e.contains("test.obj:8") && e.contains(what), "{e}");
    }
}

#[test]
fn numbers_parse_exactly() {
    let m = parse_ok("v 0.1 1e-3 -2.5\nv 1 0 0\nv 0 1 0\nf 1 2 3\n");
    assert_eq!(m.triangles[0].v0, Vec3::new(0.1, 0.001, -2.5));
}

#[test]
fn smoothing_groups_share_normals_only_within_a_group() {
    // Two equal triangles meeting at a ridge along x (vertices 3 and 4),
    // sloping down on either side. In one group, the ridge normal is
    // their average: straight along y.
    let roof = "v 0 0 0\nv 1 0 0\nv 0 1 1\nv 1 1 1\nv 0 0 2\nv 1 0 2\n";
    let m = parse_ok(&format!("{roof}s 1\nf 1 4 3\nf 3 4 6\n"));
    let ridge = m.shading_normals[0][1]; // vertex 4
    assert!(
        ridge.y.abs() > 0.999_999 && ridge.x.abs() < 1e-6 && ridge.z.abs() < 1e-6,
        "{ridge:?}"
    );
    // Each face in its own group: no sharing, so face normals.
    let m = parse_ok(&format!("{roof}s 1\nf 1 4 3\ns 2\nf 3 4 6\n"));
    assert_eq!(m.shading_normals[0][1], m.triangles[0].normal());
    // Smoothing off: flat, so no per-triangle normals at all.
    let flat = parse_ok(&format!("{roof}s off\nf 1 4 3\nf 3 4 6\n"));
    assert!(flat.shading_normals.is_empty());
}

#[test]
fn materials_come_from_mtl_in_definition_order() {
    let mtl = "newmtl red\nKd 0.8 0.1 0.1\nKs 1 1 1\nnewmtl lamp\nKd 0 0 0\nKe 5 5 4\n";
    let obj = format!("mtllib a.mtl\n{QUAD}usemtl lamp\nf 1 2 3\nusemtl red\nf 1 3 4\n");
    let m = parse(&obj, mtl).expect("valid");
    assert_eq!(m.material_names, ["red", "lamp"]);
    assert_eq!(m.triangles[0].material, 1);
    assert_eq!(m.triangles[1].material, 0);
    assert!(m.materials[1].is_emissive());
    assert_eq!(m.materials[0].albedo, Vec3::new(0.8, 0.1, 0.1));
}

#[test]
fn mistakes_are_errors_with_a_line_number() {
    let cases = [
        (format!("{QUAD}f 1 2 9\n"), "out of range"),
        (format!("{QUAD}f 1 2\n"), "three corners"),
        (format!("{QUAD}usemtl missing\nf 1 2 3\n"), "not defined"),
        ("v 1 two 3\n".to_owned(), "not a finite number"),
        (format!("{QUAD}f 1 2 0\n"), "out of range"),
        ("bogus 1 2 3\n".to_owned(), "unknown statement"),
    ];
    for (obj, needle) in cases {
        let e = parse(&obj, "").expect_err(&obj).to_string();
        assert!(e.contains(needle) && e.contains("test.obj:"), "{e}");
    }
    let e = parse(&format!("mtllib m.mtl\n{QUAD}"), "Kd 1 1 1\n").expect_err("Kd first");
    assert!(e.to_string().contains("before any newmtl"), "{e}");
}

#[test]
fn texture_maps_are_read_from_the_mtl() {
    let mtl = "newmtl wall\nKd 1 1 1\nmap_Kd textures\\brick.png\nmap_d textures\\brick.png\n\
               newmtl leaf\nmap_d textures/leaf mask.png\nmap_bump textures\\bump.png\n";
    let obj = format!(
        "mtllib lib/m.mtl\n{QUAD}vt 0 0\nvt 1 0\nvt 1 1\nusemtl wall\nf 1/1 2/2 3/3\nusemtl leaf\nf 1/1 3/3 4/2\n"
    );
    let m = ObjModel::parse(&obj, Path::new("test.obj"), |name| {
        Ok((PathBuf::from(name), mtl.to_owned()))
    })
    .expect("valid");
    // Paths are relative to the MTL's folder; the same file is listed once.
    assert_eq!(
        m.texture_files,
        [
            Path::new("lib/textures/brick.png"),
            Path::new("lib/textures/leaf mask.png")
        ]
    );
    assert_eq!(m.materials[0].albedo_texture, Some(0));
    assert_eq!(m.materials[0].cutout_texture, Some(0));
    assert_eq!(m.materials[1].albedo_texture, None, "bump maps are skipped");
    assert_eq!(m.materials[1].cutout_texture, Some(1));
    assert_eq!(m.uvs[1], [[0.0, 0.0], [1.0, 1.0], [1.0, 0.0]]);
    assert!(m.textures.is_empty(), "parse does not decode images");
}

#[test]
fn texture_mistakes_are_errors() {
    let obj = format!("mtllib m.mtl\n{QUAD}usemtl t\nf 1 2 3\n");
    let e = parse(&obj, "newmtl t\nmap_Kd -s 2 2 1 a.png\n").expect_err("option");
    assert!(e.to_string().contains("option -s"), "{e}");
    let e = parse(&obj, "newmtl t\nmap_Kd a.png\n").expect_err("no vt");
    assert!(
        e.to_string().contains("test.obj:7") && e.to_string().contains("no texture coordinates"),
        "{e}"
    );
}

/// Writes an RGBA PNG to `path`.
fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8]) {
    let file = std::fs::File::create(path).expect("create");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().expect("header");
    w.write_image_data(rgba).expect("data");
}

#[test]
fn load_decodes_the_textures_into_the_scene() {
    let dir = tempfile::tempdir().expect("temp dir");
    std::fs::create_dir(dir.path().join("tex")).expect("mkdir");
    // 2×1: a white opaque texel and a transparent one.
    write_png(
        &dir.path().join("tex/a.png"),
        2,
        1,
        &[255, 255, 255, 255, 255, 255, 255, 0],
    );
    std::fs::write(
        dir.path().join("m.mtl"),
        "newmtl t\nKd 0.5 0.5 0.5\nmap_Kd tex\\a.png\nmap_d tex\\a.png\n",
    )
    .expect("mtl");
    std::fs::write(
        dir.path().join("m.obj"),
        format!(
            "mtllib m.mtl\n{QUAD}vt 0.25 0.5\nvt 0.75 0.5\nusemtl t\nf 1/1 2/1 3/1\nf 1/2 3/2 4/2\n"
        ),
    )
    .expect("obj");
    let scene = ObjModel::load(&dir.path().join("m.obj"))
        .expect("loads")
        .into_scene("t");
    assert_eq!(scene.textures.len(), 1);
    assert_eq!(scene.albedo_at(0, 0.3, 0.3), Vec3::new(0.5, 0.5, 0.5));
    assert!(
        !scene.is_cut_out(0, 0.3, 0.3),
        "first triangle sits on the opaque texel"
    );
    assert!(
        scene.is_cut_out(1, 0.3, 0.3),
        "second on the transparent one"
    );
    assert!(scene.has_cutouts());

    std::fs::remove_file(dir.path().join("tex/a.png")).expect("rm");
    let e = ObjModel::load(&dir.path().join("m.obj")).expect_err("missing texture");
    assert!(e.to_string().contains("a.png"), "{e}");
}

#[test]
fn loaded_normals_do_not_depend_on_thread_count() {
    use crate::builtin::icosphere;
    use std::fmt::Write as _;
    let (p, f) = icosphere(3);
    let mut obj = String::from("s 1\n");
    for v in &p {
        let _ = writeln!(obj, "v {} {} {}", v.x, v.y, v.z);
    }
    for t in &f {
        let _ = writeln!(obj, "f {} {} {}", t[0] + 1, t[1] + 1, t[2] + 1);
    }
    let at = |threads: usize| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .expect("pool")
            .install(|| parse_ok(&obj))
    };
    let reference = at(1);
    for threads in [2, 8] {
        assert_eq!(at(threads), reference, "threads={threads}");
    }
}

#[test]
fn the_built_in_scenes_survive_a_round_trip_through_obj() {
    use crate::builtin::{cornell_box, cornell_spheres};
    for scene in [cornell_box(), cornell_spheres()] {
        let (obj, mtl) = write_obj(&scene, "scene.mtl");
        let back = parse(&obj, &mtl).expect("our own OBJ parses");
        assert_eq!(back.triangles, scene.triangles, "{}", scene.name);
        assert_eq!(back.materials, scene.materials, "{}", scene.name);
        assert_eq!(
            back.shading_normals, scene.shading_normals,
            "{}",
            scene.name
        );
    }
}

#[test]
fn into_scene_frames_the_model() {
    let s = parse_ok(&format!("{QUAD}f 1 2 3 4\n")).into_scene("quad");
    assert_eq!(s.camera.look_at, Vec3::new(0.5, 0.5, 0.0));
    assert!(s.camera.position.z > 1.0);
}
