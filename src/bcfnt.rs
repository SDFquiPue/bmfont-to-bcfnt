//-----------------------------------------------------------------------------------------------
//                      CODE TO CONVERT THE FONT
//-----------------------------------------------------------------------------------------------

// BCFNT format has these four sections : 
//  - CFNT  Main header then
//  - FINF	General font information then
//  - TGLP	Glyph texture sheets then
//  - CWDH	Character widths and spacing then
//  - CMAP	Mapping from character codes to glyph indices
// see https://3dbrew.org/wiki/BCFNT for more infos


use anyhow::{Context, Ok, Result, anyhow};
use std::{io::Write, path::Path};

use crate::parser::{Font, Glyph};
use crate::texture::{Texture, glyph_to_tglp_data_conversion};
use crate::bcfnt_texture_dimentions::texture_sheet_dimentions;




//-----------------------------------------------------------------------------------------------
//                      CFNT -> citrus font
//-----------------------------------------------------------------------------------------------
// Offset	Size	Description
// 0x00	    0x04	Magic Header (either CFNT or CFNU or FFNT)
// 0x04	    0x02	Endianness (0xFEFF = little, 0xFFFE = big)
// 0x06	    0x02	Header Size
// 0x08	    0x04	Version (observed to be 0x03000000)
// 0x0C	    0x04	File size (the total)
// 0x10	    0x04	Number of sections (FINF, TGLP...) to read not counting cfnt itself



// the beginning of the  CFNT header is always the same
pub const CFNT_MAGIC: &[u8; 4] = b"CFNT"; // CFNT start identifier
pub const CFNT_ENIDANNESS: u16 = 0xFEFF; // means we use little endian
pub const  CFNT_SIZE: u16 = 0x14; // size of the header is always 20
pub const  CFNT_VERSION: u32 = 0x03000000; // version 3

// the data that change are file size and number of blocks to read
#[derive(Debug, Default, Clone)]
pub struct Cfnt {
    pub file_size: u32, // total size of BCFNT file
    pub section_count: u32, // number of sections in the file not counting the CFNT  
}

impl Cfnt {
    // will write the CFNT data into a vector
    pub fn write(&self, bcfnt: &mut Vec<u8>) -> Result<()> {
        bcfnt.write_all(CFNT_MAGIC)?;
        bcfnt.write_all(&CFNT_ENIDANNESS.to_le_bytes())?;
        bcfnt.write_all(&CFNT_SIZE.to_le_bytes())?;
        bcfnt.write_all(&CFNT_VERSION.to_le_bytes())?;
        bcfnt.write_all(&self.file_size.to_le_bytes())?;
        bcfnt.write_all(&self.section_count.to_le_bytes())?;

        Ok(())
    }

}

//-----------------------------------------------------------------------------------------------
//                      FINF -> font info
//-----------------------------------------------------------------------------------------------
// Offset	Size	Description
// 0x00	    0x04	Magic Header -> 70, 73, 78, 70
// 0x04	    0x04	Section Size
// 0x08	    0x01	Font Type
// 0x09	    0x01	Line Feed
// 0x0A	    0x02	Alter Char Index -> char used when an unkown char is called
// 0x0C	    0x03	Default Width (3 bytes: Left = x offset, Glyph Width = glyph.width, Char Width = x advance)
// 0x0F	    0x01	Encoding -> idk i put 0
// 0x10	    0x04	TGLP Offset (from the start of the file + 8 to skip magic & section size)
// 0x14	    0x04	CWDH Offset (from the start of the file + 8 to skip magic & section size)
// 0x18	    0x04	CMAP Offset (from the start of the file + 8 to skip magic & section size)
// 0x1C	    0x01	Height -> common info : base
// 0x1D	    0x01	Width  -> idk ? i'll try max_width
// 0x1E	    0x01	Ascent -> common info : line height
// 0x1F	    0x01	Reserved

pub const FINF_MAGIC: &[u8; 4] = b"FINF";
pub const FINF_SIZE: u32 = 0x20;

#[derive(Debug, Default, Clone)]
pub struct Finf {
    pub font_type: u8, // don't know what the different values can be
    pub line_feed: u8, // vertical distance used when moving to the next line
    pub alter_char_index: u16, // char that will be printed when an unknown char is called (usually a ?)

    // default char metrics, define the placement of a char that has no special offset
    pub default_left_width: u8,
    pub default_glyph_width: u8,
    pub default_char_width: u8,

    pub encoding: u8, // type of encoding used (UTF-8, Unicode...) i will try 0 idk

    // offest to reach each sections 
    // !!! offset points to the beginning of the content not the begining of the section
    // and it skips the first 8 bits of the section (magic and section size)
    pub tglp_offset: u32,
    pub cwdh_offset: u32,
    pub cmap_offset: u32,

    // general font dimentions
    pub height: u8,
    pub width: u8,
    pub ascent: u8, // height of the baseline

    // a byte reserved for a future use, most likely to get multiple of 16 as FINF_SIZE
    pub reserved: u8,
}

impl Finf {
    pub fn write(&self, bcfnt: &mut Vec<u8>) -> Result<()> {

        bcfnt.write_all(FINF_MAGIC)?;
        bcfnt.write_all(&FINF_SIZE.to_le_bytes())?;

        bcfnt.write_all(&self.font_type.to_le_bytes())?;
        bcfnt.write_all(&self.line_feed.to_le_bytes())?;
        bcfnt.write_all(&self.alter_char_index.to_le_bytes())?;

        bcfnt.write_all(&self.default_left_width.to_le_bytes())?;
        bcfnt.write_all(&self.default_glyph_width.to_le_bytes())?;
        bcfnt.write_all(&self.default_char_width.to_le_bytes())?;

        bcfnt.write_all(&self.encoding.to_le_bytes())?;

        bcfnt.write_all(&self.tglp_offset.to_le_bytes())?;
        bcfnt.write_all(&self.cwdh_offset.to_le_bytes())?;
        bcfnt.write_all(&self.cmap_offset.to_le_bytes())?;

        bcfnt.write_all(&self.height.to_le_bytes())?;
        bcfnt.write_all(&self.width.to_le_bytes())?;
        bcfnt.write_all(&self.ascent.to_le_bytes())?;

        bcfnt.write_all(&self.reserved.to_le_bytes())?;

        Ok(())
    }
}

//-----------------------------------------------------------------------------------------------
//                      TGLP -> texture glyph
//-----------------------------------------------------------------------------------------------
// Offset	Size	Description
// 0x00	    0x04	Magic Header TGLP -> 84, 71, 76, 80
// 0x04	    0x04	Section Size
// 0x08	    0x01	Cell Width
// 0x09	    0x01	Cell Height
// 0x0A	    0x01	Baseline Position -> font.
// 0x0B	    0x01	Max Character Width
// 0x0C	    0x04	Sheet Size
// 0x10	    0x02	Number of Sheets
// 0x12	    0x02	Sheet Image Format 0-13: (RGBA8, RGB8, RGBA5551, RGB565, RGBA4, LA8, HILO8, L8, A8, LA4, L4, A4, ETC1, ETC1A4)
// 0x14	    0x02	Number of columns
// 0x16	    0x02	Number of rows
// 0x18	    0x02	Sheet Width
// 0x1A	    0x02	Sheet Height
// 0x1C	    0x04	Sheet Data Offset
// 0x20     4*n     Glyph pixels, for RGBA the size is 4 * number of glyphs

pub const TGLP_MAGIC: &[u8; 4] = b"TGLP";

// the tglp header is always 32 bytes long but the data after varies in size
pub const TGLP_HEADER_SIZE: u32 = 0x20;

// fot the RGBA texture format
pub const TGLP_RGBA8: u16 = 0x00;

// the sheet_data_offset is usually 8192 which i don't understand cause it makes a lot of empty space
pub const TGLP_DATA_OFFSET: u32 = 0x2000;

#[derive(Debug, Default, Clone)]
pub struct Tglp {
    // section size is calculated in the implementation

    pub cell_width: u8,
    pub cell_height: u8,

    pub baseline_position: u8,

    // Widest character x advance in the font
    pub max_char_width: u8, 

    // the sheet size in bytes not in pixel so nb of pixels * 4
    pub sheet_size: u32,
    pub number_of_sheets: u16,


    //	Sheet Image Format 0-13: (RGBA8, RGB8, RGBA5551, RGB565, RGBA4, LA8, HILO8, L8, A8, LA4, L4, A4, ETC1, ETC1A4)
    pub sheet_image_format: u16, 

    pub number_of_columns: u16,
    pub number_of_rows: u16,

    // has to be powers of two
    pub sheet_width: u16,
    pub sheet_height: u16,

    // offset from the start of the sheet to got to the texture image data 
    // it is not the offset from tglp but from the start of the bcfnt, it is the position of the data
    pub sheet_data_offset: u32, 

    // the actual texture image data
    pub texture_data: Vec<u8>,
}

impl Tglp {
    pub fn write(&self, bcfnt: &mut Vec<u8>) -> Result<()> {

        if self.number_of_sheets > 1 {
            return Err(anyhow!("Currently supports only one texture sheet"));
        }

        // *4 cause rgba takes 4 bytes by pixel
        let expected_size = self.sheet_width as usize * self.sheet_height as usize * 4;

        if expected_size != self.texture_data.len() as usize {
            return Err(anyhow!("Texture data is {} bytes long when it should be {} bytes long", 
            self.texture_data.len(), expected_size));
        }

        // should not happen with this ENORMOUS data offset, but one day i will reduce it
        if bcfnt.len() + TGLP_HEADER_SIZE as usize > TGLP_DATA_OFFSET as usize {
            return Err(anyhow!("Your data should start at {} bytes but your header after that at {} bytes",
            bcfnt.len() + TGLP_HEADER_SIZE as usize, TGLP_DATA_OFFSET as usize));
        }

        // how big THE_GAP is
        let THE_GAP = TGLP_DATA_OFFSET as usize - bcfnt.len() - TGLP_HEADER_SIZE as usize;

        // if all that is good we can write

        bcfnt.write_all(TGLP_MAGIC)?;

        // section size is  : section header + len of texture sheet data + THE GAP 
        let section_size: u32 = TGLP_HEADER_SIZE + self.texture_data.len() as u32 + THE_GAP as u32;
        bcfnt.write_all(&section_size.to_le_bytes())?;

        bcfnt.write_all(&self.cell_width.to_le_bytes())?;
        bcfnt.write_all(&self.cell_height.to_le_bytes())?;

        bcfnt.write_all(&self.baseline_position.to_le_bytes())?;
        bcfnt.write_all(&self.max_char_width.to_le_bytes())?;


        bcfnt.write_all(&self.sheet_size.to_le_bytes())?;
        bcfnt.write_all(&self.number_of_sheets.to_le_bytes())?;

        bcfnt.write_all(&self.sheet_image_format.to_le_bytes())?;

        bcfnt.write_all(&self.number_of_columns.to_le_bytes())?;
        bcfnt.write_all(&self.number_of_rows.to_le_bytes())?;

        bcfnt.write_all(&self.sheet_width.to_le_bytes())?;
        bcfnt.write_all(&self.sheet_height.to_le_bytes())?;

        bcfnt.write_all(&self.sheet_data_offset.to_le_bytes())?;

        // Filling the big gap with the zero values
        bcfnt.resize(bcfnt.len() + THE_GAP, 0);

        bcfnt.write_all(&self.texture_data)?;

        Ok(())
    }
}


//-----------------------------------------------------------------------------------------------
//                      CWDH -> character width
//-----------------------------------------------------------------------------------------------
// Offset	Size	                        Description
// 0x00	    0x04	                        Magic Header CWDH -> 67, 87, 68, 72
// 0x04	    0x04	                        Section Size
// 0x08	    0x02	                        Start Index
// 0x0A	    0x02	                        End Index
// 0x0C	    0x04	                        Next CWDH Offset
// 0x10	    3 * (EndIndex - StartIndex + 1)	Char Widths (3 bytes: Left, Glyph Width, Char Width)

// stores Left-side bearing, glyph width and advance on byte each for each glyph 
pub const CWDH_MAGIC: &[u8; 4] = b"CWDH";
pub const CWDH_HEADER_SIZE: u32 = 0x10;

// size of the whole section, rounded up to a multiple of 4 so the CMAP that comes after is aligned for the 3DS CPU
pub fn cwdh_section_size(number_of_glyphs: u32) -> u32 {
    CWDH_HEADER_SIZE + (3 * number_of_glyphs).next_multiple_of(4)
}


#[derive(Debug, Default, Clone)]
pub struct  Cwdh {
    // section size will be calculated later

    pub first_glyph_index: u16, // index of the first glyph in the new sheet (will be 0)
    pub last_glyph_index: u16, // index of the last glyph in the new sheet

    pub next_cwdh_offset: u32,

    // each glyphs will have 3 bytes for left (xoffset), glyph width and char width (xadvance)
    pub glyph_widths: Vec<[i8; 3]>,
}

impl Cwdh {
    pub fn write(&self, bcfnt: &mut Vec<u8>) -> Result<()> {

        if self.last_glyph_index < self.first_glyph_index {
            return Err(anyhow!("Your last glyph index : {}, is smaller that your first: {}",
            self.last_glyph_index, self.first_glyph_index));
        }

        let expected_number_of_glyphs = self.last_glyph_index - self.first_glyph_index + 1;

        if expected_number_of_glyphs as usize != self.glyph_widths.len() {
            return Err(anyhow!("Number of glyphs and number of glyphs width don't match\n
            {} glyphs but {} glyph width", expected_number_of_glyphs, self.glyph_widths.len()));
        }

        let section_size: u32 = cwdh_section_size(expected_number_of_glyphs as u32);
        let section_end = bcfnt.len() + section_size as usize;

        bcfnt.write_all(CWDH_MAGIC)?;

        bcfnt.write_all(&section_size.to_le_bytes())?;

        bcfnt.write_all(&self.first_glyph_index.to_le_bytes())?;
        bcfnt.write_all(&self.last_glyph_index.to_le_bytes())?;

        bcfnt.write_all(&self.next_cwdh_offset.to_le_bytes())?;

        // here we can use push because it is single byte values
        for left_glyph_width_char_width in &self.glyph_widths {
            bcfnt.push(left_glyph_width_char_width[0] as u8);
            bcfnt.push(left_glyph_width_char_width[1] as u8);
            bcfnt.push(left_glyph_width_char_width[2] as u8);
        }

        // empty bytes to reach the multiple of 4
        bcfnt.resize(section_end, 0);

        Ok(())
    }
    
}

//-----------------------------------------------------------------------------------------------
//                      CMAP -> character map
//-----------------------------------------------------------------------------------------------
// maps each letter to it's unicode value
// Offset	Size	        Description
// 0x00	    0x04	        Magic Header CMAP - 67, 77, 65, 80
// 0x04	    0x04	        Section Size
// 0x08	    0x02	        Code Begin
// 0x0A	    0x02	        Code End
// 0x0C	    0x02	        Mapping Method (0 = Direct, 1 = Table, 2 = Scan)
// 0x0E	    0x02	        Reserved?
// 0x10	    0x04	        Next CMAP Offset
// 0x14     method dependant

pub const CMAP_MAGIC: &[u8; 4] = b"CMAP";
pub const CMAP_HEADER_SIZE: u32 = 0x14;

#[derive(Debug, Default, Clone)]
pub struct Cmap {
    // section size is calculated in the implementation

    pub code_begin: u16, // code of the first character (id of the first char in the .fnt)
    pub code_end: u16, // code of the last character (id of the last char in the .fnt)

    // 0 = Direct, 1 = Table, 2 = Scan, we'll use direct
    // Direct considers the glyphs to be in alphetical order and
    // calculate the next letter with glyph index = character code - code begin + index offset
    pub mapping_method: u16, 
    // two byte reserved for a future use
    pub reserved: u16, 

    // offset from start of bcfnt to next cmap + 8 (here 0 since we only have one cmap)
    pub next_cmap_offset: u32, 

    // since we use direct method mapping we only need one id which is the id_offset so just code_begin
    pub glyph_ids: Vec<u16>, 
}


impl Cmap {
    pub fn write(&self, bcfnt: &mut Vec<u8>) -> Result<()> {

        // Cmap header is 14 bytes long + each id is sotred on 2 bytes
        let section_size: u32 = CMAP_HEADER_SIZE + (self.glyph_ids.len() as u32 * 2);

        bcfnt.write_all(CMAP_MAGIC)?;
        bcfnt.write_all(&section_size.to_le_bytes())?;

        bcfnt.write_all(&self.code_begin.to_le_bytes())?;
        bcfnt.write_all(&self.code_end.to_le_bytes())?;

        bcfnt.write_all(&self.mapping_method.to_le_bytes())?;

        bcfnt.write_all(&self.reserved.to_le_bytes())?;
        bcfnt.write_all(&self.next_cmap_offset.to_le_bytes())?;

        for id in &self.glyph_ids {
            bcfnt.write_all(&id.to_le_bytes())?;
        }

        Ok(())
    }
    
}


//-----------------------------------------------------------------------------------------------
//                      BCFNT -> bitmap citrus font
//-----------------------------------------------------------------------------------------------
// Should make a struct for it but i wanna dev the actual game so i'll do it in the future

pub fn make_bcfnt(font: &Font, texture: &Texture)
-> Result<Vec<u8>> {

    let number_of_glyphs = font.declared_glyph_count;

    // max_width and max height will be the dimentions of all the glyphs
    let max_width = font.glyphs.iter()
        .map(|glyph| glyph.width)
        .max()
        .unwrap_or(0);

    // taking the y_offset into account in the max height
    let max_height = font.glyphs.iter()
        .map(|glyph| glyph.y_offset.max(0) as u32 + glyph.height)
        .max()
        .unwrap_or(0);

    let texture_sheet_dimentions = texture_sheet_dimentions(
        number_of_glyphs, 
        max_width, 
        max_height
    )?;
    
    // since we use the table mapping method we need a mapping table to acount fot potential missing glyph ids in the font
    // for that we need the first and last ID in the .fnt and create a map of size (last_id - first_id)
    // that will contain 0xFFFF if the glyph is not in the font and new id if the font does have it
    let first_id = font.glyphs.iter()
        .map(|glyph| glyph.id)
        .min()
        .unwrap_or(0) as u16;

    let last_id = font.glyphs.iter()
        .map(|glyph| glyph.id)
        .max()
        .unwrap_or(0) as u16;

    // then we create the mapping table
    let mut cmap_table = vec![0xFFFF; (last_id as usize - first_id as usize) + 1];

    // we replace the values for wich we have an id
    for (glyph_index, glyph) in font.glyphs.iter().enumerate() {
        if glyph.id >= first_id as u32
        && glyph.id <= last_id as u32 {
            cmap_table[(glyph.id - first_id as u32) as usize] = glyph_index as u16;
        }
    }


    let mut bcfnt: Vec<u8> = Vec::new();

    let cfnt_size: u32 = CFNT_SIZE as u32;
    let finf_size: u32 = FINF_SIZE;

    // there is a gap of empty data in tglp
    let THE_GAP: u32 = TGLP_DATA_OFFSET - finf_size - cfnt_size - TGLP_HEADER_SIZE;
    // contains the ehader -> the gap -> the texture data taht is 4 bytes for each pixels (red, green, blue and alpha)
    let tglp_size: u32 = TGLP_HEADER_SIZE + THE_GAP as u32 + (4 * texture_sheet_dimentions["sheet_size"]);
    // 3 * font.declared_glyph_count cause we store left, glyph width and char width for each glyph
    let cwdh_size: u32 = cwdh_section_size(number_of_glyphs);

    // this one depends on the mapping method, rn i only do direct so it's 1 id written on 2 bytes
    let cmap_size: u32 = CMAP_HEADER_SIZE + (2 * cmap_table.len()) as u32;
    let file_size: u32 = cfnt_size + finf_size + tglp_size + cwdh_size + cmap_size;

    //-------------
    // CFNT

    // 4 sections after the cfnt : finf, tglp, cwdh and cmap
    let section_count: u32 = 4;

    let cfnt: Cfnt = Cfnt { 
        file_size, 
        section_count,
    };

    //-------------
    // FINF
    
    // the char that will be printed in case an unkown char is called
    // if there is a question mark we take it otherwhise we just take the first char
    let alter_char_index: u16 = font.glyphs.iter()
        .position(|glyph| glyph.id == '?' as u32)
        .unwrap_or(0) as u16;

    let default_glyph: &Glyph = &font.glyphs[alter_char_index as usize];

    let finf_tglp_offset: u32 = 8 + cfnt_size + finf_size;
    let finf_cwdh_offset: u32 = finf_tglp_offset + tglp_size;
    let finf_cmap_offset: u32 = finf_cwdh_offset + cwdh_size;

    // did not understand the defference between finf line_feed and height
    let finf: Finf = Finf { 
        font_type: 0, 

        line_feed: font.common_infos.line_height as u8, 

        alter_char_index: alter_char_index,

        default_left_width: default_glyph.x_offset as u8,
        default_glyph_width: default_glyph.width as u8,
        default_char_width: default_glyph.x_advance as u8,

        encoding: 0,

        // we add 8 because the offset skips the "magic" and "section size" values
        tglp_offset: finf_tglp_offset, 
        cwdh_offset: finf_cwdh_offset, 
        cmap_offset: finf_cmap_offset,

        height: font.common_infos.base as u8, 
        width: max_width as u8, 
        ascent: font.common_infos.line_height as u8, 

        reserved: 0,
    };

    //-------------
    // TGLP

    let max_char_width: u8 = font.glyphs.iter()
    .map(|glyph| glyph.x_advance)
    .max()
    .unwrap_or(0) as u8;

    let flat_tglp_data = glyph_to_tglp_data_conversion(&font, &texture)?;

    let tglp: Tglp = Tglp { 
        cell_width: max_width as u8, 
        cell_height: max_height as u8, 

        baseline_position: font.common_infos.base as u8,
        max_char_width: max_char_width, // max x advance

        number_of_sheets: font.common_infos.pages as u16, 
        sheet_size: texture_sheet_dimentions["sheet_size"] * 4, 
        sheet_image_format: 0, // 0 for RGBA8 

        number_of_columns: texture_sheet_dimentions["column_count"] as u16, 
        number_of_rows: texture_sheet_dimentions["row_count"] as u16, 

        sheet_width: texture_sheet_dimentions["sheet_width"] as u16, 
        sheet_height: texture_sheet_dimentions["sheet_height"] as u16, 

        // offset is usually defined as 0x20000 too much is a lot i think
        sheet_data_offset: TGLP_DATA_OFFSET,

        texture_data: flat_tglp_data,
    };


    //-------------
    // CWDH

    let mut glyph_width: Vec<[i8; 3]> = Vec::new();

    for glyph in &font.glyphs {
        glyph_width.push([
            glyph.x_offset as i8,
            glyph.width as i8,
            glyph.x_advance as i8
        ]);
    }

    let cwdh: Cwdh = Cwdh { 
        first_glyph_index: 0, 
        last_glyph_index: (font.declared_glyph_count - 1) as u16, 
        next_cwdh_offset: 0, 
        glyph_widths: glyph_width,
    };

    //-------------
    // CMAP

    let cmap: Cmap = Cmap { 
        code_begin: first_id, 
        code_end: last_id, 
        mapping_method: 1, // table method
        reserved: 0, 
        next_cmap_offset: 0, 
        glyph_ids: cmap_table,
    };


    //----------------------------------------------------------
    // WRITING THE DATA INTO THE BCFNT


    //-------------
    // CFNT WRITE
    cfnt.write(&mut bcfnt).context("Failed to write the CFNT")?;

    // CFNT magic check
    let actual_cfnt = [bcfnt[0], bcfnt[1], bcfnt[2], bcfnt[3]];
    if  actual_cfnt != *b"CFNT" {
        return Err(anyhow!("CFNT magic is off\nexpected {:?}\nfound    {:?}",
    b"CFNT", actual_cfnt));
    }

    let len_cfnt = bcfnt.len();
    // length check
    if len_cfnt != cfnt_size as usize {
        return Err(anyhow!("CFNT size does not match\nexpected size : {cfnt_size}\n actual size : {len_cfnt}"));
    }



    //-------------
    //FINF WRITE

    finf.write(&mut bcfnt).context("Failed to write the FINF")?;
    let len_finf = bcfnt.len() - len_cfnt;

    let actual_finf = [bcfnt[CFNT_SIZE as usize + 0], bcfnt[CFNT_SIZE as usize + 1], 
                                bcfnt[CFNT_SIZE as usize + 2], bcfnt[CFNT_SIZE as usize + 3]];
    // magic check
    if actual_finf != *b"FINF" {
        return Err(anyhow!("FINF magic is off\nexpected {:?}\nfound    {:?}",
    b"FINF", actual_finf));
    }

    // length check
    if len_finf != finf_size as usize {
        return Err(anyhow!("FINF size does not match\nexpected size : {finf_size}\nactual size : {len_finf}"));
    }


    //-------------
    //TGLP WRITE

    tglp.write(&mut bcfnt).context("Failed to write the TGLP")?;

    let len_tglp = bcfnt.len() - len_finf - len_cfnt;

    let actual_tglp = [bcfnt[finf_tglp_offset as usize - 8], bcfnt[finf_tglp_offset as usize - 7], 
                                bcfnt[finf_tglp_offset as usize - 6], bcfnt[finf_tglp_offset as usize - 5]];
    // magic check
    if actual_tglp != *b"TGLP" {
        return Err(anyhow!("TGLP magic is off\nexpected {:?}\nfound    {:?}",
    b"TGLP", actual_tglp))
    }

    // length check
    if len_tglp != tglp_size as usize {
        return Err(anyhow!("TGLP size does not match\nexpected size : {tglp_size}\nactual size : {len_tglp}"));
    }

    //-------------
    //CWDH WRITE

    cwdh.write(&mut bcfnt).context("Failed to write the CWDH")?;

    let len_cwdh = bcfnt.len() - len_finf - len_cfnt - len_tglp;

    let actual_cwdh = [bcfnt[finf_cwdh_offset as usize - 8], bcfnt[finf_cwdh_offset as usize - 7], 
                                bcfnt[finf_cwdh_offset as usize - 6], bcfnt[finf_cwdh_offset as usize - 5]];
    // magic check
    if actual_cwdh != *b"CWDH" {
        return Err(anyhow!("CWDH magic is off\nexpected {:?}\nfound    {:?}",
    b"CWDH", actual_cwdh));
    }

    // length check
    if len_cwdh != cwdh_size as usize {
        return Err(anyhow!("CWDH size does not match\nexpected size : {cwdh_size}\nactual size : {len_cwdh}"));
    }





    //-------------
    //CMAP WRITE

    cmap.write(&mut bcfnt).context("Failed to write the CMAP")?;

    let len_cmap = bcfnt.len() - len_finf - len_cfnt - len_tglp - len_cwdh;

    let actual_cmap = [bcfnt[finf_cmap_offset as usize - 8], bcfnt[finf_cmap_offset as usize - 7], 
                                bcfnt[finf_cmap_offset as usize - 6], bcfnt[finf_cmap_offset as usize - 5]];
    
    
    // magic check
    if actual_cmap != *b"CMAP" {
        return Err(anyhow!("CMAP magic is off\nexpected {:?}\nfound : {:?}",
    b"CMAP", actual_cmap));
    }

    // length check
    if len_cmap != cmap_size as usize {
        return Err(anyhow!("CMAP size does not match\nexpected size : {cmap_size}\nactual size : {len_cmap}"));
    }

    Ok(bcfnt)
}