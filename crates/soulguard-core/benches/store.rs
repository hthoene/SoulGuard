//! Speed of reading and writing `regions.yml` with 50,000 regions, each with an owner and three
//! flags. The goal: read within a second.

use std::fmt::Write as _;
use std::hint::black_box;
use std::io;
use std::time::Duration;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use soulguard_core::store::{read, write};

const REGIONS: u32 = 50_000;

fn file() -> String {
    let mut text = "regions:\n".to_owned();
    for number in 0..REGIONS {
        let (x, z) = (number % 224 * 64, number / 224 * 64);
        let (to_x, to_z) = (x + 47, z + 47);
        // Writing into a text never fails.
        let _ = write!(
            text,
            "    plot_{number}:
        type: cuboid
        min: {{x: {x}, y: -64, z: {z}}}
        max: {{x: {to_x}, y: 319, z: {to_z}}}
        priority: 0
        flags:
            pvp: deny
            use: allow
            greeting: 'Welcome to plot {number}!'
        owners:
            unique-ids: [0ea8eca3-dbf6-47cc-9d1a-c64b{number:08x}]
        members: {{}}
"
        );
    }
    text
}

fn store(c: &mut Criterion) {
    let text = file();
    let mut group = c.benchmark_group("regions.yml");
    group.sample_size(10);
    group.warm_up_time(Duration::from_millis(500));
    group.measurement_time(Duration::from_secs(4));
    group.throughput(Throughput::Bytes(text.len() as u64));
    group.bench_function("read", |b| {
        b.iter(|| black_box(read("regions.yml", &text)));
    });
    if let Ok(loaded) = read("regions.yml", &text) {
        group.bench_function("write", |b| {
            b.iter(|| write(&loaded.regions, &mut io::sink()));
        });
    }
    group.finish();
}

criterion_group!(benches, store);
criterion_main!(benches);
