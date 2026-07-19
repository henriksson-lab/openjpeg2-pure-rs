// Standalone DWT micro-benchmark (dev tool): it drives the library exactly as the
// translated C harness does (passing &mut where the fn takes &, staged Default init)
// and is not part of the library API surface.
#![allow(
    clippy::needless_pass_by_ref_mut,
    clippy::needless_range_loop,
    clippy::unnecessary_mut_passed,
    clippy::field_reassign_with_default
)]

use openjp2::openjp2::{dwt, openjpeg, tcd, thread};
use std::env;
use std::ptr;
use std::time::Instant;

fn get_value(i: u32) -> i32 {
    (i as i32 % 511) - 256
}

struct Args {
    decode: bool,
    irreversible: bool,
    check: bool,
    size: i32,
    offset_x: u32,
    offset_y: u32,
    num_resolutions: u32,
    num_threads: usize,
}

impl Args {
    fn parse() -> Self {
        let mut args = Args {
            decode: true,
            irreversible: false,
            check: false,
            size: 16384 - 1,
            offset_x: ((16384 - 1 + 1) / 2 - 1) as u32,
            offset_y: ((16384 - 1 + 1) / 2 - 1) as u32,
            num_resolutions: 6,
            num_threads: 0,
        };

        let argv: Vec<String> = env::args().collect();
        let mut i = 1;
        while i < argv.len() {
            match argv[i].as_str() {
                "-decode" => args.decode = true,
                "-encode" => args.decode = false,
                "-I" => args.irreversible = true,
                "-check" => args.check = true,
                "-size" if i + 1 < argv.len() => {
                    args.size = argv[i + 1].parse().expect("invalid -size");
                    args.offset_x = (args.size as u32).div_ceil(2).wrapping_sub(1);
                    args.offset_y = (args.size as u32).div_ceil(2).wrapping_sub(1);
                    i += 1;
                }
                "-num_threads" if i + 1 < argv.len() => {
                    args.num_threads = argv[i + 1].parse().expect("invalid -num_threads");
                    i += 1;
                }
                "-num_resolutions" if i + 1 < argv.len() => {
                    args.num_resolutions = argv[i + 1].parse().expect("invalid -num_resolutions");
                    assert!((1..=32).contains(&args.num_resolutions));
                    i += 1;
                }
                "-offset" if i + 2 < argv.len() => {
                    args.offset_x = argv[i + 1].parse().expect("invalid -offset x");
                    args.offset_y = argv[i + 2].parse().expect("invalid -offset y");
                    i += 2;
                }
                _ => panic!("usage: bench_dwt_rs [-decode|-encode] [-I] [-size value] [-check] [-num_resolutions val] [-offset x y] [-num_threads val]"),
            }
            i += 1;
        }

        if args.irreversible && args.check {
            panic!("-I and -check are not compatible");
        }

        args
    }
}

fn init_tilec(args: &Args) -> tcd::opj_tcd_tilecomp {
    let x0 = args.offset_x as i32;
    let y0 = args.offset_y as i32;
    let x1 = x0 + args.size;
    let y1 = y0 + args.size;
    let n_values = ((x1 - x0) as usize) * ((y1 - y0) as usize);

    let mut data_storage = Vec::with_capacity(n_values);
    for i in 0..n_values {
        let value = get_value(i as u32);
        if args.irreversible {
            data_storage.push((value as f32).to_bits() as i32);
        } else {
            data_storage.push(value);
        }
    }

    let mut resolutions_storage =
        vec![tcd::opj_tcd_resolution::default(); args.num_resolutions as usize];
    let mut level_no = args.num_resolutions;
    for res in &mut resolutions_storage {
        level_no -= 1;
        let scale = 1i64 << level_no;
        res.x0 = ((i64::from(x0) + scale - 1) >> level_no) as i32;
        res.y0 = ((i64::from(y0) + scale - 1) >> level_no) as i32;
        res.x1 = ((i64::from(x1) + scale - 1) >> level_no) as i32;
        res.y1 = ((i64::from(y1) + scale - 1) >> level_no) as i32;
    }

    let mut tilec = tcd::opj_tcd_tilecomp {
        x0,
        y0,
        x1,
        y1,
        numresolutions: args.num_resolutions,
        minimum_num_resolutions: args.num_resolutions,
        data_storage,
        resolutions_storage,
        ..Default::default()
    };
    tilec.data = tilec.data_storage.as_mut_ptr();
    tilec.data_size = tilec.data_storage.len() * std::mem::size_of::<i32>();
    tilec.data_size_needed = tilec.data_size;
    tilec.resolutions = tilec.resolutions_storage.as_mut_ptr();
    tilec.resolutions_size = tilec.resolutions_storage.len() as u32;
    tilec
}

fn main() {
    let args = Args::parse();
    let mut thread_pool =
        thread::opj_thread_pool_create(args.num_threads).expect("thread pool creation failed");
    let thread_pool_ptr = std::ptr::NonNull::from(thread_pool.as_mut());

    let tilec = init_tilec(&args);
    let mut tcd_tile = tcd::opj_tcd_tile {
        x0: tilec.x0,
        y0: tilec.y0,
        x1: tilec.x1,
        y1: tilec.y1,
        numcomps: 1,
        comps: vec![tilec],
        ..Default::default()
    };
    let mut tcd_image = tcd::opj_tcd_image {
        tiles: &mut tcd_tile,
        tile_storage: None,
    };
    let mut image_comp = openjpeg::opj_image_comp {
        dx: 1,
        dy: 1,
        ..Default::default()
    };
    let mut image = openjpeg::opj_image {
        numcomps: 1,
        comps: &mut image_comp,
        ..Default::default()
    };
    let mut tcd = tcd::opj_tcd::default();
    tcd.thread_pool = Some(thread_pool_ptr);
    tcd.whole_tile_decoding = true;
    tcd.win_x0 = tcd_tile.x0 as u32;
    tcd.win_y0 = tcd_tile.y0 as u32;
    tcd.win_x1 = tcd_tile.x1 as u32;
    tcd.win_y1 = tcd_tile.y1 as u32;
    tcd.tcd_image = &mut tcd_image;
    tcd.image = &mut image;
    tcd.cp = ptr::null_mut();

    let tilec = tcd_tile.comps.as_mut_ptr();
    let start = Instant::now();
    unsafe {
        let result = if args.decode {
            if args.irreversible {
                dwt::opj_dwt_decode_real(
                    tcd.whole_tile_decoding,
                    tcd.thread_pool,
                    tilec,
                    (*tilec).numresolutions,
                )
            } else {
                dwt::opj_dwt_decode(
                    tcd.whole_tile_decoding,
                    tcd.thread_pool,
                    tilec,
                    (*tilec).numresolutions,
                )
            }
        } else if args.irreversible {
            dwt::opj_dwt_encode_real(tcd.thread_pool, tilec)
        } else {
            dwt::opj_dwt_encode(tcd.thread_pool, tilec)
        };
        result.expect("DWT failed");

        if args.check && !args.irreversible {
            if args.decode {
                dwt::opj_dwt_encode(tcd.thread_pool, tilec).expect("check encode failed");
            } else {
                dwt::opj_dwt_decode(
                    tcd.whole_tile_decoding,
                    tcd.thread_pool,
                    tilec,
                    (*tilec).numresolutions,
                )
                .expect("check decode failed");
            }
            for (idx, value) in (*tilec).data_storage.iter().enumerate() {
                assert_eq!(*value, get_value(idx as u32), "difference at idx {idx}");
            }
        }
    }
    let elapsed = start.elapsed();
    println!(
        "time for {}: wallclock = {:.03} s",
        if args.decode {
            "dwt_decode"
        } else {
            "dwt_encode"
        },
        elapsed.as_secs_f64()
    );

    drop(thread_pool);
}
