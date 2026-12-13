use super::*;
use crate::weights::convert_bs_roformer_to_safetensors;
use std::io::Write;

fn write_stored_zip(path: &Path, files: &[(&str, &[u8])]) {
    let mut out = Vec::new();
    let mut cd = Vec::new();

    for &(name, data) in files {
        let lh_off = out.len() as u32;
        let crc = crc32fast::hash(data);
        let nb = name.as_bytes();

        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // STORED
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(nb);
        out.extend_from_slice(data);

        cd.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        cd.extend_from_slice(&20u16.to_le_bytes());
        cd.extend_from_slice(&20u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&crc.to_le_bytes());
        cd.extend_from_slice(&(data.len() as u32).to_le_bytes());
        cd.extend_from_slice(&(data.len() as u32).to_le_bytes());
        cd.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u32.to_le_bytes());
        cd.extend_from_slice(&lh_off.to_le_bytes());
        cd.extend_from_slice(nb);
    }

    let cd_off = out.len() as u32;
    let cd_sz = cd.len() as u32;
    out.extend_from_slice(&cd);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_sz.to_le_bytes());
    out.extend_from_slice(&cd_off.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());

    std::fs::File::create(path)
        .unwrap()
        .write_all(&out)
        .unwrap();
}

fn push_pkl_str(pkl: &mut Vec<u8>, s: &str) {
    pkl.push(b'X');
    pkl.extend_from_slice(&(s.len() as u32).to_le_bytes());
    pkl.extend_from_slice(s.as_bytes());
}

fn push_tensor_entry(
    pkl: &mut Vec<u8>,
    name: &str,
    storage_key: &str,
    shape: &[u8],
    stride: &[u8],
) {
    push_pkl_str(pkl, name);
    pkl.extend_from_slice(b"ctorch._utils\n_rebuild_tensor_v2\n");
    pkl.push(b'(');
    pkl.push(b'(');
    push_pkl_str(pkl, "storage");
    pkl.extend_from_slice(b"ctorch\nFloatStorage\n");
    push_pkl_str(pkl, storage_key);
    push_pkl_str(pkl, "cpu");
    pkl.extend_from_slice(&[b'K', 4, b't', b'Q']);
    pkl.extend_from_slice(&[b'K', 0]); // offset 0
    pkl.push(b'(');
    for &d in shape {
        pkl.extend_from_slice(&[b'K', d]);
    }
    pkl.push(b't');
    pkl.push(b'(');
    for &st in stride {
        pkl.extend_from_slice(&[b'K', st]);
    }
    pkl.push(b't');
    pkl.extend_from_slice(&[0x89, b'}', b't', b'R']);
}

#[test]
fn pure_rust_ckpt_head_pruning_and_safetensors_roundtrip() {
    let dir = tempfile::tempdir().expect("tempdir");
    let ckpt_path = dir.path().join("mock_roformer.ckpt");
    let out_st_path = dir.path().join("pruned_fp16.safetensors");

    let mut pkl = vec![0x80, 2, b'}', b'('];
    push_tensor_entry(&mut pkl, "final_norm.gamma", "0", &[2], &[1]);
    push_tensor_entry(
        &mut pkl,
        "mask_estimators.0.to_freqs.0.weight",
        "1",
        &[2, 2],
        &[2, 1],
    );
    push_tensor_entry(
        &mut pkl,
        "mask_estimators.1.to_freqs.0.weight",
        "2",
        &[2, 2],
        &[2, 1],
    );
    push_tensor_entry(
        &mut pkl,
        "mask_estimators.2.to_freqs.0.weight",
        "3",
        &[2, 2],
        &[2, 1],
    );
    pkl.extend_from_slice(b"u.");

    let t0: Vec<u8> = [1.25_f32, 0.75_f32]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let t1: Vec<u8> = [10.0_f32, 20.0, 30.0, 40.0]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let t2: Vec<u8> = [99.0_f32; 4].iter().flat_map(|v| v.to_le_bytes()).collect();
    let t3: Vec<u8> = [1.0_f32, 2.0, 3.0, 4.0]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();

    write_stored_zip(
        &ckpt_path,
        &[
            ("archive/data.pkl", &pkl),
            ("archive/data/0", &t0),
            ("archive/data/1", &t1),
            ("archive/data/2", &t2),
            ("archive/data/3", &t3),
        ],
    );

    let meta = convert_bs_roformer_to_safetensors(
        &ckpt_path,
        &out_st_path,
        &["drums", "unused_banjo", "vocals"],
        Some(&["vocals", "drums"]),
        true,
    )
    .expect("convert ckpt");
    assert_eq!(meta.kept_num_stems, 2);
    assert_eq!(meta.num_tensors, 3);

    let loaded = SafetensorsFile::open(&out_st_path).expect("open safetensors");
    assert_eq!(
        loaded.meta("final_norm.gamma").unwrap().dtype,
        TensorDtype::F32
    );
    assert_eq!(
        loaded
            .meta("mask_estimators.0.to_freqs.0.weight")
            .unwrap()
            .dtype,
        TensorDtype::F16
    );
    // "vocals" (orig 2) became new index 0; "drums" (orig 0) became new index 1!
    let (_, v0) = loaded
        .read_f32_vec("mask_estimators.0.to_freqs.0.weight")
        .unwrap();
    let (_, v1) = loaded
        .read_f32_vec("mask_estimators.1.to_freqs.0.weight")
        .unwrap();
    assert_eq!(v0, vec![1.0, 2.0, 3.0, 4.0]);
    assert_eq!(v1, vec![10.0, 20.0, 30.0, 40.0]);
}

#[test]
fn parses_real_bs_roformer_torch_ckpt_when_cached() {
    let Some(home) = dirs::home_dir() else { return };
    let real_ckpt =
        home.join("Library/Caches/Oxitone/Models/ace-music-v1/stems-raw/anchor_4stem.ckpt");
    if !real_ckpt.is_file() {
        return;
    }
    let archive = crate::weights::pickle_ckpt::TorchCkptArchive::open(&real_ckpt)
        .expect("Failed to open real PyTorch anchor_4stem.ckpt in pure Rust");
    assert_eq!(archive.tensors.len(), 1355);
    let gamma_desc = archive
        .tensors
        .get("final_norm.gamma")
        .expect("missing final_norm.gamma");
    assert_eq!(gamma_desc.shape, vec![384]);
    let gamma_vals = archive.read_tensor_f32(gamma_desc).expect("read gamma f32");
    assert_eq!(gamma_vals.len(), 384);
}
