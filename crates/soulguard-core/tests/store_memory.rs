//! Memory of writing regions. A single test, because the counters cover the whole process.

use std::fmt::Write as _;
use std::io;

use soulguard_core::store::{read, write};

#[global_allocator]
static ALLOC: alloc_counter::Counting = alloc_counter::Counting;

#[test]
fn writing_needs_no_memory_for_each_region() {
    let mut text = "regions:\n".to_owned();
    for number in 0..5000 {
        writeln!(
            text,
            "  r{number}: {{type: cuboid, min: {{x: {number}, y: 0, z: 0}}, \
             max: {{x: {number}, y: 9, z: 9}}, flags: {{greeting: 'Hi {number}'}}}}"
        )
        .unwrap();
    }
    let regions = read("regions.yml", &text).unwrap().regions;
    let (result, usage) = alloc_counter::measure(|| write(&regions, &mut io::sink()));
    result.unwrap();
    assert!(usage.peak_bytes < 64 * 1024, "{} bytes", usage.peak_bytes);
}
