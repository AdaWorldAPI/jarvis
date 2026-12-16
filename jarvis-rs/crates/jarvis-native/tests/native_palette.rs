//! External-crate alignment witnesses for lance-graph #1336/#1337.
//!
//! Jarvis consumes the closed native kernels. It does not reconstruct float
//! metrics, reshape the resident bytes, or materialize Cartesian populations.

use cognitive_shader_driver::{
    PaletteLut, PalettePerturbation, PaletteState, ProductAddress12, Quad8, PALETTE_LUT_LEN,
};

fn law(mut f: impl FnMut(u8, u8) -> u8) -> Box<[u8; PALETTE_LUT_LEN]> {
    let mut entries = vec![0_u8; PALETTE_LUT_LEN];
    for left in 0_u16..=255 {
        for right in 0_u16..=255 {
            let address = (left << 8 | right) as usize;
            entries[address] = f(left as u8, right as u8);
        }
    }
    entries
        .into_boxed_slice()
        .try_into()
        .expect("a Palette256 law is exactly 65,536 bytes")
}

#[test]
fn the_same_four_bytes_are_two_direct_palette_addresses() {
    let quad = Quad8::new(0x12, 0x34, 0x56, 0x78);
    assert_eq!(core::mem::size_of::<Quad8>(), 4);
    assert_eq!(quad.bytes(), [0x12, 0x34, 0x56, 0x78]);
    let (left, right) = quad.palette_pairs();
    assert_eq!((left.0, right.0), (0x1234, 0x5678));
    assert_eq!(quad.bytes(), [0x12, 0x34, 0x56, 0x78]);
}

#[test]
fn compose4_is_three_closed_law_reads_not_a_four_code_cross_table() {
    let relation = law(|a, b| a ^ b);
    let perturb = law(|a, b| a.wrapping_add(b));
    let kernel = PalettePerturbation::new(PaletteLut::new(&relation), PaletteLut::new(&perturb));
    let input = Quad8::new(10, 3, 7, 5);
    let (left, right) = input.palette_pairs();
    let native = kernel.compose4(
        PaletteState(input.bytes()[0]),
        PaletteState(input.bytes()[1]),
        PaletteState(input.bytes()[2]),
        PaletteState(input.bytes()[3]),
    );

    let r0 = relation[left.index()];
    let r1 = relation[right.index()];
    let expected = perturb[(usize::from(r0) << 8) | usize::from(r1)];
    assert_eq!(native, PaletteState(expected));
    assert_eq!(native, PaletteState(11));
    assert_eq!(input.bytes(), [10, 3, 7, 5], "input bytes did not move");
}

#[test]
fn bounded_hops_retain_one_native_byte() {
    let relation = law(|a, b| a ^ b);
    let perturb = law(|state, relation| state.wrapping_add(relation));
    let kernel = PalettePerturbation::new(PaletteLut::new(&relation), PaletteLut::new(&perturb));
    let path = [
        (PaletteState(1), PaletteState(2)),
        (PaletteState(2), PaletteState(4)),
        (PaletteState(3), PaletteState(6)),
        (PaletteState(4), PaletteState(8)),
    ];
    let expected = path
        .iter()
        .fold(0_u8, |state, &(a, b)| state.wrapping_add(a.0 ^ b.0));
    assert_eq!(kernel.hops(PaletteState(0), &path), PaletteState(expected));
    assert_eq!(core::mem::size_of::<PaletteState>(), 1);
}

#[test]
fn product_addresses_fold_directly_in_lexicographic_order() {
    let quad = Quad8::new(0b0000_0101, 0b0000_1010, 0b0001_0000, 0b1000_0001);
    assert_eq!(quad.occupied_len(), 8);
    let native = quad.fold_product((0_usize, 0_u32), |(count, sum), address| {
        (count + 1, sum + u32::from(address.raw()))
    });

    let mut independent = (0_usize, 0_u32);
    for a in [0_u8, 2] {
        for b in [1_u8, 3] {
            for c in [4_u8] {
                for d in [0_u8, 7] {
                    let address = ProductAddress12::try_new(a, b, c, d).unwrap();
                    independent.0 += 1;
                    independent.1 += u32::from(address.raw());
                }
            }
        }
    }
    assert_eq!(native, independent);

    let dense = Quad8::new(0xff, 0xff, 0xff, 0xff);
    let count = dense.fold_product(0_usize, |count, _| count + 1);
    assert_eq!(count, 4096);
}
