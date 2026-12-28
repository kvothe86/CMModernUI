// The image base and section alignment leave the original game's address range free; pack.py turns the gap into a section.
fn main() {
    for a in ["--image-base,0x400000", "--disable-dynamicbase", "--disable-reloc-section", "--section-alignment,0x1000000"] {
        println!("cargo:rustc-link-arg-bins=-Wl,{a}");
    }
}
