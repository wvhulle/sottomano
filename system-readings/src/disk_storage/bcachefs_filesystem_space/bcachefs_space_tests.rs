use super::*;

fn device_with(free_gib: u64, allowed_data: AllowedDeviceData, state: &str) -> BcachefsDeviceSpace {
    BcachefsDeviceSpace {
        label: String::new(),
        partition: String::new(),
        state: state.to_owned(),
        free: ByteSize::gib(free_gib),
        capacity: ByteSize::gib(1000),
        allowed_data,
    }
}

fn space_with(devices: Vec<BcachefsDeviceSpace>, metadata_replicas: usize) -> BcachefsSpace {
    BcachefsSpace {
        devices,
        metadata_replicas,
        data_replicas: 1,
        compression: "zstd".to_owned(),
        background_compression: "none".to_owned(),
        compressed_extents: CompressedExtents::default(),
        snapshot_deletion: SnapshotDeletion::Idle,
    }
}

#[test]
fn two_replicas_are_limited_by_the_second_emptiest_device() {
    let space = space_with(
        vec![
            device_with(10, AllowedDeviceData::DataAndMetadata, "rw"),
            device_with(50, AllowedDeviceData::DataAndMetadata, "rw"),
            device_with(900, AllowedDeviceData::DataOnly, "rw"),
        ],
        2,
    );
    assert_eq!(space.metadata_headroom(), ByteSize::gib(10));
}
