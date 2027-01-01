# bmfont-to-bcfnt
Converts a BMfont font (.fnt and .tga) to the citro 3DS BCFNT format.

Takes in the path to your .fnt and .tga file and gives you a .bcfnt that can be used for a 3DS.

Call this in the terminal with:
```
cargo run --release -- path_to_descriptor.fnt path_to_texture.tga -o font_name.bcfnt
```
