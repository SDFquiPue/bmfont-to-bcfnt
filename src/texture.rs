//-----------------------------------------------------------------------------------------------
//                      LIBS
//-----------------------------------------------------------------------------------------------
use image::{RgbaImage};
use std::path::Path;
use anyhow::{Context, Result, anyhow};

use crate::parser::Font;


use std::collections::{HashMap};
use crate::bcfnt_texture_dimentions::texture_sheet_dimentions;

//-----------------------------------------------------------------------------------------------
//                      STRUTURE THAT READS .TGA FILES (IMAGE OF THE LETTERS)
//-----------------------------------------------------------------------------------------------

pub struct Texture {
    pub image: RgbaImage,
}

impl Texture {
    pub fn load(path: &Path) -> Result<Self> {
        let texture_image = image::open(path)
        .context(format!("Could not find the texture file {}", path.display()))?
        .to_rgba8();

        Ok(Texture { 
            image: texture_image 
        })
    }

    pub fn width(&self) -> u32{self.image.width()}
    pub fn height(&self) -> u32{self.image.height()}

    pub fn get_pixel(&self, x: u32, y: u32) -> Result<[u8; 4]> {
        if x < self.width() && y < self.height() {
            Ok(self.image.get_pixel(x, y).0)
        } else {
            return Err(anyhow!("Pixel ({x}, {y}) is outside of the {}x{} texture sheet", self.width(), self.height()));
        }
    }

    pub fn validate(&self, font: &Font) -> Result<()> {
        let texture_width = self.width();
        let texture_height = self.height();

        // sometimes the .fnt gives a .tga that is wrong for some reason ? but if the glyphs fits it's no reason to stop
        if texture_width != font.common_infos.scale_width || texture_height != font.common_infos.scale_height {
            eprintln!(
                "Texture file dimentions do not match the .fnt expected dimentions\n
                Texture file dimentions {texture_width}x{texture_height}
                Expected dimentions {} x {}
                The file described from the .fnt is {}", 
                font.common_infos.scale_width, font.common_infos.scale_height, font.pages[0].file
            )
        }

        // check if all the glyphs fit in the .tga
        for glyph in &font.glyphs {
            let glyph_right = glyph.x + glyph.width;
            let glyph_bottom = glyph.y + glyph.height;

            if glyph_right > texture_width || glyph_bottom > texture_height {
                return Err(anyhow!(
                "Glyph {} is out of bound\n
                Position ({}, {}), Size : {}, {}",
                glyph.id, glyph.x, glyph.y, glyph.width, glyph.height
            ))
            }
        }

        Ok(())
    }

}





//-----------------------------------------------------------------------------------------------
//        GLYPHS TEXTURE CONVERSION FUNCTION
//-----------------------------------------------------------------------------------------------

// where the shape of the letters is stored in the .tga
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GlyphChannel {
    Alpha,
    Rgb,
}

impl GlyphChannel {
    // how much of the pixel is covered by the letter : 0 = empty, 255 = full
    fn coverage(self, pixel: [u8; 4]) -> u8 {
        match self {
            GlyphChannel::Alpha => pixel[3],
            GlyphChannel::Rgb => pixel[0].max(pixel[1]).max(pixel[2]),
        }
    }
}

// Depending on the font, the letters are in the alpha channel (with RGB all white) or in RGB (with alpha empty or full).
// The .fnt can't be trusted for that (the .tga may have been edited after the export) so we look at the pixels :
// a channel that has the same value everywhere can't contain letters
pub fn find_glyph_channel(font: &Font, texture: &Texture) -> Result<GlyphChannel> {
    // (min, max) of the coverage that each channel would give
    let mut alpha_range = (255u8, 0u8);
    let mut rgb_range = (255u8, 0u8);

    for glyph in &font.glyphs {
        for y in glyph.y..glyph.y + glyph.height {
            for x in glyph.x..glyph.x + glyph.width {
                let pixel = texture.get_pixel(x, y)?;

                let alpha = GlyphChannel::Alpha.coverage(pixel);
                alpha_range = (alpha_range.0.min(alpha), alpha_range.1.max(alpha));

                let rgb = GlyphChannel::Rgb.coverage(pixel);
                rgb_range = (rgb_range.0.min(rgb), rgb_range.1.max(rgb));
            }
        }
    }

    let alpha_has_shapes = alpha_range.0 < alpha_range.1;
    let rgb_has_shapes = rgb_range.0 < rgb_range.1;

    match (alpha_has_shapes, rgb_has_shapes) {
        (true, false) => Ok(GlyphChannel::Alpha),
        (false, true) => Ok(GlyphChannel::Rgb),
        // alpha is the normal place for the letters, except if the font has an outline and stores it there
        (true, true) => {
            if font.font_infos.outline > 0 && font.common_infos.alpha_channel == 1 {
                Ok(GlyphChannel::Rgb)
            } else {
                Ok(GlyphChannel::Alpha)
            }
        }
        (false, false) => Err(anyhow!(
            "No letters found in the texture, every glyph pixel is the same. Is it the right .tga for this .fnt ?"
        )),
    }
}

pub fn make_glyph_cell(
    font: &Font, 
    texture: &Texture, 
    glyph_channel: GlyphChannel,
    glyph_id: usize, 
    cell_width: u32, 
    cell_height: u32
)-> Result<Vec<[u8; 4]>> {
    // we need to make a glyph that is well positionned in it's glyph cell.
    // for that we need the right padding to be the xoffset 
    // and yoffset is the offset distance from the top line
    let glyph = &font.glyphs[glyph_id];
    let y_shift = glyph.y_offset.max(0) as u32;
    let mut glyph_texture: Vec<[u8; 4]> = Vec::new();

    // glyphs must have a size that fits the cell, so we need to add blank pixels to fill the cell
    // iterate to have the right cell height
    for y in 0..cell_height {
        // iterate to have the right cell width
        for x in 0..cell_width {
            // if it is a pixel from the glyph we add it but shift it down by y_shift
            if x < glyph.width
            && y >= y_shift
            && (y - y_shift) < glyph.height {

                let p = texture.get_pixel(
                        glyph.x + x,
                        glyph.y + (y - y_shift)
                )?;

                // citro2d text mode uses ONLY texture alpha as the glyph mask:
                //   texenv0.a   = vtxcolor.a * texture0.a
                //   texenv0.rgb = vtxcolor.rgb        (texture RGB is ignored)
                // so we put the shape of the letter in alpha, wherever it was in the .tga
                let coverage = glyph_channel.coverage(p); // keep antialiasing

                glyph_texture.push([255, 255, 255, coverage]);
            }
            // if not we put in the blank pixel
            else {
                glyph_texture.push([0, 0, 0, 0] as [u8; 4]);
            }
        }
    }

    Ok(glyph_texture)
}


// function to put all the glyphs in the font into the right sized cells
pub fn encapsulate_glyphs(
    font: &Font, 
    texture: &Texture, 
    cell_width: u32, 
    cell_height: u32
) -> Result<Vec<Vec<[u8; 4]>>> {

    let mut glyphs_in_cells: Vec<Vec<[u8; 4]>> = Vec::new();

    let glyph_channel = find_glyph_channel(font, texture)?;
    println!("Letters found in the {glyph_channel:?} channel of the texture");

    for g_id in 0..font.glyphs.len() {
        let new_glyph_texture = make_glyph_cell(
            &font, 
            &texture,
            glyph_channel,
            g_id,
            cell_width, 
            cell_height
        ).context(anyhow!("Failed on glyph {g_id}"))?;

    glyphs_in_cells.push(new_glyph_texture.clone());
    }

    Ok(glyphs_in_cells)
}

// this takes in all the glyphs that have been encapsulated in the max_width x max_height cells
// and turn them into a sigle lined pixel vector to it can be written in the tglp section
pub fn make_tglp_sheet(
    glyphs_in_cells: Vec<Vec<[u8; 4]>>,
    texture_sheet_dimentions: HashMap<&str, u32>,
    cell_width: u32,
    cell_height: u32,
) -> Result<Vec<[u8; 4]>>
{
        // we initialize a texture sheet sheet with empty pixels
        let mut tglp_data: Vec<[u8; 4]> = vec![[0, 0, 0, 0]; texture_sheet_dimentions["sheet_size"] as usize];

        let column_count = texture_sheet_dimentions["column_count"];
        let row_count = texture_sheet_dimentions["row_count"];

        let sheet_width = texture_sheet_dimentions["sheet_width"];

        // libctru calculates index with -> line = idx / nRows, row = idx % nRows,
        // so glyphs are calculated columns by columns
        for current_glyph_index in 0..glyphs_in_cells.len() as u32 {
            let c = current_glyph_index % column_count; // column
            let r = current_glyph_index / column_count; // row

            if r >= row_count {
                break; 
            }

            
            let current_glyph = &glyphs_in_cells[current_glyph_index as usize];

            // +1 to add a pixel gap between each lines as expected by libctru
            let origin_x = c * (cell_width + 1) + 1;
            let origin_y = r * (cell_height + 1) + 1;

            for y in 0..cell_height {
                for x in 0..cell_width {
                    let sheet_x = origin_x + x;
                    let sheet_y = origin_y + y;
                    let tglp_sheet_index = (sheet_y * sheet_width + sheet_x) as usize;
                    tglp_data[tglp_sheet_index] = current_glyph[(y * cell_width + x) as usize];
                }
            }
        }

        Ok(tglp_data)
}

// ok so the 3DS GPU uses a thing called swizzling, 
// in the case of the 3DS the image is processed as 8x8 pixel grids instead of one long pixel vector
// se we need a function to rearange our pixels into these pixel grids

// this is the ids of the positions we need to swap in the texture pixels to get a swizzled grid
const REARANGE: [[usize; 4]; 12] = [
    [2, 8, 16, 4], [3, 9, 17, 5], [6, 10, 24, 20], [7, 11, 25, 21],
    [14, 26, 28, 22], [15, 27, 29, 23], [34, 40, 48, 36], [35, 41, 49, 37],
    [38, 42, 56, 52], [39, 43, 57, 53], [46, 58, 60, 54], [47, 59, 61, 55],
];

// Function for one 8 x 8 grid
fn swizzle_grid(grid: &mut [[u8; 4]; 64]) {

    for ids in REARANGE {
        // temporary value to not loose the pixel contained in grid[ids[0]]
        let tmp = grid[ids[0]];

        grid[ids[0]] = grid[ids[1]];
        grid[ids[1]] = grid[ids[2]];
        grid[ids[2]] = grid[ids[3]];
        grid[ids[3]] = tmp;
    }

    // another permutation of pixels to fit the 3DS processor needs
    for (id_1, id_2) in [(12, 18), (13, 19), (44, 50), (45, 51)] {
        grid.swap(id_1, id_2);
    }
}

// Funtion to swizzle a hole texture sheet
pub fn swizzle_sheet(
    texture_sheet: &[[u8; 4]], 
    sheet_width: u32, 
    sheet_height: u32
) -> Vec<[u8; 4]> {

    // the GPU reads the sheet tile by tile : the 64 pixels of the first 8x8 grid, then the 64 pixels
    // of the grid on its right, etc... so the grids have to be written one after the other
    // and NOT put back at their x, y position like in a normal image
    let mut swizzled_sheet: Vec<[u8; 4]> = Vec::with_capacity(texture_sheet.len());

    let mut grid = [[0u8; 4]; 64];

    // we iterate over the sheet 8px by 8px
    for y_8 in (0..sheet_height as usize).step_by(8) {
        for x_8 in (0..sheet_width as usize).step_by(8) {

            // then we create our 8 x 8 pixel grid
            for px in 0..64 {
                grid[px] = texture_sheet[(y_8 + px/8) * sheet_width as usize + x_8 + px % 8];
            }
            
            // we swizzle that grid and add it at the end of the new sheet
            swizzle_grid(&mut grid);
            swizzled_sheet.extend_from_slice(&grid);
        }
    }
    return swizzled_sheet
}


// makes a vector of pixel for the tglp data section from a font and a texture file
pub fn glyph_to_tglp_data_conversion(
    font: &Font,
    texture: &Texture,
) -> Result<Vec<u8>>
{
    //----------------------------------------------------------------------------------
    // if in need of optimization we can avoid recalculating all this by putting them in fn args
    let number_of_glyphs = font.declared_glyph_count;

    // max_width and max height will be the dimentions of all the glyphs
    let cell_width = font.glyphs.iter()
        .map(|glyph| glyph.width)
        .max()
        .unwrap_or(0);

    // max cell height is the one with the biggest glyph height + y_offset
    let cell_height = font.glyphs.iter()
        .map(|glyph| glyph.y_offset.max(0) as u32 + glyph.height)
        .max()
        .unwrap_or(0);

    let texture_sheet_dimentions = texture_sheet_dimentions(
        number_of_glyphs, cell_width, cell_height)?;


    //----------------------------------------------------------------------------------


    let glyphs_in_cells = encapsulate_glyphs(
        font,
        texture,
        cell_width,
        cell_height
    )?;


    let tglp_data = make_tglp_sheet(
        glyphs_in_cells, 
        texture_sheet_dimentions.clone(), 
        cell_width, 
        cell_height
    )?;

    // we swizzle the texture data
    let swizzled_data = swizzle_sheet(
        &tglp_data, 
        texture_sheet_dimentions["sheet_width"], 
        texture_sheet_dimentions["sheet_height"]
    );

    // we flatten it to a Vec<u8> to be able to write it
    let mut flatten_tglp_data: Vec<u8> = Vec::new();

    // and for some reason the pixels on 3DS are A, B, R, G and not R, G, B, A
    for pixel in &swizzled_data {
        flatten_tglp_data.push(pixel[3]); // A
        flatten_tglp_data.push(pixel[2]); // B
        flatten_tglp_data.push(pixel[1]); // G
        flatten_tglp_data.push(pixel[0]); // R
    }

    Ok(flatten_tglp_data)
}

//-----------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::Glyph;

    // a 2x1 font with one letter : left pixel empty, right pixel full
    fn channel_of(empty: [u8; 4], full: [u8; 4], outline: u32, alpha_channel: u32) -> Result<GlyphChannel> {
        let mut font = Font::default();
        font.font_infos.outline = outline;
        font.common_infos.alpha_channel = alpha_channel;
        font.glyphs.push(Glyph {
            id: 65, x: 0, y: 0, width: 2, height: 1,
            x_offset: 0, y_offset: 0, x_advance: 2, page: 0, channel: 15,
        });
        let image = RgbaImage::from_raw(2, 1, [empty, full].concat()).unwrap();
        find_glyph_channel(&font, &Texture { image })
    }

    #[test]
    fn letters_are_found_in_the_right_channel() {
        let (black, white) = ([0, 0, 0], [255, 255, 255]);
        let px = |rgb: [u8; 3], a: u8| [rgb[0], rgb[1], rgb[2], a];

        // RGB all white, even when the .fnt pretends that alpha is the outline
        assert_eq!(channel_of(px(white, 0), px(white, 255), 0, 0).unwrap(), GlyphChannel::Alpha);
        assert_eq!(channel_of(px(white, 0), px(white, 255), 0, 1).unwrap(), GlyphChannel::Alpha);
        // alpha empty or full
        assert_eq!(channel_of(px(black, 0), px(white, 0), 0, 1).unwrap(), GlyphChannel::Rgb);
        assert_eq!(channel_of(px(black, 255), px(white, 255), 0, 4).unwrap(), GlyphChannel::Rgb);
        // letters in both, then a real outline in alpha
        assert_eq!(channel_of(px(black, 0), px(white, 255), 0, 1).unwrap(), GlyphChannel::Alpha);
        assert_eq!(channel_of(px(black, 0), px(white, 255), 2, 1).unwrap(), GlyphChannel::Rgb);
        // nothing to draw
        assert!(channel_of(px(white, 255), px(white, 255), 0, 0).is_err());
    }

    // where the 3DS GPU looks for the pixel (x, y) : tiles are stored one after the other,
    // and inside a tile the bits of x and y are interleaved (Morton order)
    fn gpu_pixel_index(x: usize, y: usize, sheet_width: usize) -> usize {
        let tile = (y / 8) * (sheet_width / 8) + x / 8;
        let mut index_in_tile = 0;
        for bit in 0..3 {
            index_in_tile |= ((x >> bit) & 1) << (2 * bit);
            index_in_tile |= ((y >> bit) & 1) << (2 * bit + 1);
        }
        tile * 64 + index_in_tile
    }

    #[test]
    fn swizzled_sheet_is_readable_by_the_gpu() {
        // several tiles wide and high, to catch tiles stored in the wrong place
        for (width, height) in [(8, 8), (32, 16), (16, 64)] {
            // every pixel is unique
            let sheet: Vec<[u8; 4]> = (0..width * height).map(|i: u32| i.to_le_bytes()).collect();
            let swizzled = swizzle_sheet(&sheet, width, height);

            assert_eq!(swizzled.len(), sheet.len());
            for y in 0..height as usize {
                for x in 0..width as usize {
                    assert_eq!(
                        swizzled[gpu_pixel_index(x, y, width as usize)],
                        sheet[y * width as usize + x],
                        "pixel ({x}, {y}) of the {width}x{height} sheet"
                    );
                }
            }
        }
    }
}
