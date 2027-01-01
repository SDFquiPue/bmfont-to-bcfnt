//-----------------------------------------------------------------------------------------------
//                      CODE TO READ .FNT FILES (FONT METADATA)
//-----------------------------------------------------------------------------------------------

// libs
use anyhow::{Context, Result, anyhow};

// fs for file reading, path is a var type for path
use std::fs;
use std::path::Path;


//----------------------------------------------------------------------------------
//          STRUCTURES
//----------------------------------------------------------------------------------

// might add some fontInfos in the future idk
#[derive(Debug, Default)]
pub struct FontInfo{
    pub face: String, // font name
    pub outline: u32, // thickness of the outline drawn around the glyphs (0 = no outline)
}


#[derive(Debug, Default)]
pub struct CommonInfo {
    pub line_height: u32, // upper line of the font
    pub base: u32, // base line of the font (ex: "a" is on it, "g" goes under it)
    pub scale_width: u32, // width (length) of the texture sheet
    pub scale_height: u32, // height of the texture file
    pub pages: u32, // number of pages of the texture file 
    pub alpha_channel: u32, // what the .fnt says is in the alpha channel : 0 = glyph, 1 = outline, 2 = both, 3 = zero, 4 = one
}


#[derive(Debug)]
pub struct Page {
    pub id: u32, // page number
    pub file: String, // name of the file the page refers to
}

// infos about the individual glyphs, added debug to print the glyph
#[derive(Debug)]
pub struct Glyph {
    pub id: u32, // glyph id
    pub x: u32, // x coord of the glyph
    pub y: u32, // y coord of the glyph
    pub width: u32, // width of the glyph in the texture file
    pub height: u32, // heigth of the glyph in the texture file
    pub x_offset: i32, // glyphs can be printed with an offet ->
    pub y_offset: i32, // like "é" and "|" dont start at the same place from the cusor 
    pub x_advance: u32, // how much the cursor moves right when writing the glyph
    pub page: u32, // wich page of the texture file the glyph is on
    pub channel: u32, // color channel of the glyph 1 = blue, 2 = green, 4 = red, 8 = alpha 15 = all
}

#[derive(Debug)]
pub struct Kerning {
    pub first: u32, // id of the first glyph
    pub second: u32, // id of the seconf glyph
    pub amount: i32, // change of space between the letters
}

// the struc that got all the infos we need from the .fnt
#[derive(Debug, Default)]
pub struct Font {
    pub font_infos: FontInfo,
    pub common_infos: CommonInfo,
    pub pages: Vec<Page>,
    pub glyphs: Vec<Glyph>,
    pub kernings: Vec<Kerning>,
    pub declared_glyph_count: u32,
    pub declared_kerning_count: u32,
}


//----------------------------------------------------------------------------------
//          FUNCTIONS
//----------------------------------------------------------------------------------
// parses a line in a tuple : first value is the line type (chars, kernings, common...) second is a vector with values of the line
fn parse_line(line: &str)
-> Result<(String, Vec<(String, String)>)> // returns line type, and the vector of the line keys
{
    let line_type: String;
    let mut keys_and_values: Vec<(String, String)> = Vec::new();

    let (first, rest) = line.split_once(char::is_whitespace).context("Line is empty")?;

    line_type = first.to_string();

    // it is disgusting but allows to get the title even tho the title got whitespaces
    if line_type == "info" {
        let key_name = rest.split('"').nth(0).unwrap().replace("=", "").to_string();
        let font_name = rest.split('"').nth(1).unwrap().to_string();
        keys_and_values.push((key_name, font_name));

        // the outline is after the title so we can read it normally
        if let Some(outline) = rest.split_whitespace().find_map(|content| content.strip_prefix("outline=")) {
            keys_and_values.push(("outline".to_string(), outline.to_string()));
        }
        Ok((line_type, keys_and_values))
    } else {

        for content in rest.split_whitespace(){
            keys_and_values.push((content.split("=").nth(0).unwrap().to_string(), 
            content.split("=").nth(1).unwrap().to_string()));
        }

        Ok((line_type, keys_and_values))
    }
}

// the line type is in the fist value of the parsed line tuple
fn check_type(parsed_line: &(String, Vec<(String, String)>))
-> &str {
    return &parsed_line.0;
}

// check if a given field exists and return it's value if it does
fn read_field<'a> (data: &'a Vec<(String, String)>, field: &str) -> Result<&'a str> {

    if let Some(i) = data.iter().find(|(key, _)| key == field) {
        Ok(i.1.as_str())
    } else {
        return Err(anyhow!("Could not find the field : {}", field));
    }
}

// fonctions to read data and convert with parse()
fn read_field_u32 (data: &Vec<(String, String)>, field: &str) -> Result<u32> {
    let converted: u32 = read_field(data, field)?
    .parse().context(format!("Couldn't convert '{}' in the field {field} to u32", read_field(data, field)?))?;

    Ok(converted)
}

fn read_field_i32 (data: &Vec<(String, String)>, field: &str) -> Result<i32> {
    let converted: i32 = read_field(data, field)?
    .parse().context(format!("Couldn't convert '{}' in the field {field}  to i32", read_field(data, field)?))?;

    Ok(converted)
}

fn get_font_infos(parsed_line: &(String, Vec<(String, String)>)) -> Result<FontInfo> {
    if check_type(parsed_line) != "info" {
        return Err(anyhow!("Can't get font info from the data for {}", parsed_line.0));
    }

    Ok(FontInfo{
        face: read_field(&parsed_line.1, "face")?.to_string(),
        // not every .fnt has it
        outline: read_field_u32(&parsed_line.1, "outline").unwrap_or(0),
    })
}

fn get_common_infos(parsed_line: &(String, Vec<(String, String)>)) -> Result<CommonInfo> {
    if check_type(parsed_line) != "common"{
        return Err(anyhow!("Can't get common info from the data for {}", parsed_line.0));
    }

    Ok(CommonInfo { 
        line_height: read_field_u32(&parsed_line.1, "lineHeight")?, 
        base: read_field_u32(&parsed_line.1, "base")?, 
        scale_width: read_field_u32(&parsed_line.1, "scaleW")?, 
        scale_height: read_field_u32(&parsed_line.1, "scaleH")?, 
        pages: read_field_u32(&parsed_line.1, "pages")?, 
        // not every .fnt has it
        alpha_channel: read_field_u32(&parsed_line.1, "alphaChnl").unwrap_or(0),
    })
}

fn make_page_from(parsed_line: &(String, Vec<(String, String)>)) -> Result<Page> {
    if check_type(parsed_line) != "page" {
        return  Err(anyhow!("Cannot build page from the data for {}", parsed_line.0));
    }

    Ok(Page {
        id: read_field_u32(&parsed_line.1, "id")?,
        file: read_field(&parsed_line.1, "file")?.to_string(),
    })
}

// create a glyph from the values in a vector
fn make_glyph_from(parsed_line: &(String, Vec<(String, String)>)) -> Result<Glyph> {

    if check_type(parsed_line) != "char" {
        return Err(anyhow!("Cannot build glyph from the data for {}", parsed_line.0));
    }
    
    let glyph_data = &parsed_line.1;
    

    Ok(Glyph { 
        id: read_field_u32(glyph_data, "id")?, 
        x: read_field_u32(glyph_data, "x")?, 
        y: read_field_u32(glyph_data, "y")?, 
        width: read_field_u32(glyph_data, "width")?, 
        height: read_field_u32(glyph_data, "height")?, 
        x_offset: read_field_i32(glyph_data, "xoffset")?, 
        y_offset: read_field_i32(glyph_data, "yoffset")?, 
        x_advance: read_field_u32(glyph_data, "xadvance")?,
        page: read_field_u32(glyph_data, "page")?, 
        channel: read_field_u32(glyph_data, "chnl")?
    })
    
}

fn make_kerning_from(parsed_line: &(String, Vec<(String, String)>)) -> Result<Kerning> {
    if check_type(parsed_line) != "kerning" {
        return Err(anyhow!("Cannot build glyph from the data for {}", parsed_line.0));
    }

    Ok(Kerning { 
        first: read_field_u32(&parsed_line.1, "first")?, 
        second: read_field_u32(&parsed_line.1, "second")?, 
        amount: read_field_i32(&parsed_line.1, "amount")?, 
    })
}


//----------------------------------------------------------------------------------
//          STRUCT IMPLEMENTATIONS
//----------------------------------------------------------------------------------

impl Font {
    // function that will extract all the data from the .fnt
    pub fn load(path: &Path) -> Result<Self> {

        let mut font = Font::default();

        let fnt_content = fs::read_to_string(path)
        .with_context(|| format!("Could not find the file {}", path.display()))?;

        let mut parsed_line: (String, Vec<(String, String)>);
        let mut line_type: String;
        let mut line_content: Vec<(String, String)>;

        for (line_number,line) in fnt_content.split("\n").enumerate(){

            if line.split_whitespace().count() < 1 {
                continue; // we skip empty lines
            }

            parsed_line = parse_line(line)?;
            // after these lines
            // line_type = parsed_line.0;
            // line_content = parsed_line.1;
            // rust considers the attributes of parse line to be emptyed into line_type and line_content
            // so we can't use parsed line afterwards. To avoid that we have to clone them
            (line_type, line_content) = parsed_line.clone();
            

            match line_type.as_str(){
                "info" => {font.font_infos = get_font_infos(&parsed_line)
                    .context(format!("Failed on line {}", line_number + 1))?}

                "common" => {font.common_infos = get_common_infos(&parsed_line)
                    .context(format!("Failed on line {}", line_number + 1))?}

                "page" => {font.pages.push(make_page_from(&parsed_line)
                    .context(format!("Failed on line {}", line_number + 1))?);}

                "chars" => {font.declared_glyph_count = read_field_u32(&line_content, "count")
                    .context(format!("Failed on line {}", line_number + 1))?}

                "char" => {font.glyphs.push(make_glyph_from(&parsed_line)
                    .context(format!("Failed on line {}", line_number + 1))?);}

                "kernings" => {font.declared_kerning_count = read_field_u32(&line_content, "count")
                    .context(format!("Failed on line {}", line_number + 1))?}

                "kerning" => {font.kernings.push(make_kerning_from(&parsed_line)
                    .context(format!("Failed on line {}", line_number + 1))?)}

                // this line means that for any other case we do nothing
                _ => {}
            }
            
        }

        Ok(font)


    }
}