use blazediff::{DiffOptions, DiffResult, Image, diff};
use std::collections::HashSet;
use std::io::Cursor;

pub const COMPARE_TOLERANCE: f64 = 5.0;
pub const COMPARE_THRESHOLD: f64 = COMPARE_TOLERANCE / 100.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoryDescriptor {
    pub id: String,
    pub skip: bool,
    pub has_image: bool,
}

impl StoryDescriptor {
    pub fn new(id: impl Into<String>, skip: bool, has_image: bool) -> Self {
        Self {
            id: id.into(),
            skip,
            has_image,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClassificationPlan {
    pub same: Vec<String>,
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub skip: Vec<String>,
    pub compare: Vec<String>,
}

pub fn classify_story_sets(
    reference: &[StoryDescriptor],
    test: &[StoryDescriptor],
) -> ClassificationPlan {
    let reference_ids: HashSet<&str> = reference.iter().map(|story| story.id.as_str()).collect();
    let test_ids: HashSet<&str> = test.iter().map(|story| story.id.as_str()).collect();
    let reference_by_id: std::collections::HashMap<&str, &StoryDescriptor> = reference
        .iter()
        .map(|story| (story.id.as_str(), story))
        .collect();

    let mut plan = ClassificationPlan::default();
    for story in test {
        if !reference_ids.contains(story.id.as_str()) {
            plan.added.push(story.id.clone());
        }
    }
    for story in reference {
        if !test_ids.contains(story.id.as_str()) {
            plan.removed.push(story.id.clone());
        }
    }

    for story in test {
        let Some(reference_story) = reference_by_id.get(story.id.as_str()) else {
            continue;
        };
        if story.skip {
            plan.skip.push(story.id.clone());
        } else if !story.has_image || !reference_story.has_image {
            plan.same.push(story.id.clone());
        } else {
            plan.compare.push(story.id.clone());
        }
    }

    plan
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImagePairOutcome {
    Identical,
    Different { diff_png: Vec<u8> },
    Unreadable,
}

pub fn compare_image_pair(reference_png: &[u8], test_png: &[u8]) -> ImagePairOutcome {
    compare_image_pair_with_threshold(reference_png, test_png, COMPARE_THRESHOLD)
}

pub fn compare_image_pair_with_threshold(
    reference_png: &[u8],
    test_png: &[u8],
    threshold: f64,
) -> ImagePairOutcome {
    let (Ok(reference_rgba), Ok(test_rgba)) = (
        image::load_from_memory_with_format(reference_png, image::ImageFormat::Png)
            .map(|image| image.into_rgba8()),
        image::load_from_memory_with_format(test_png, image::ImageFormat::Png)
            .map(|image| image.into_rgba8()),
    ) else {
        return ImagePairOutcome::Unreadable;
    };

    let width = reference_rgba.width().max(test_rgba.width());
    let height = reference_rgba.height().max(test_rgba.height());
    let reference_image = pad_image(to_image(reference_rgba), width, height);
    let test_image = pad_image(to_image(test_rgba), width, height);

    let mut output = Image::new(width, height);
    let options = DiffOptions {
        threshold,
        ..Default::default()
    };
    let result = match diff(&reference_image, &test_image, Some(&mut output), &options) {
        Ok(result) => result,
        Err(_) => return ImagePairOutcome::Unreadable,
    };

    match result {
        DiffResult::Compared { identical, .. } => {
            if identical {
                ImagePairOutcome::Identical
            } else {
                match encode_png(&output.data, width, height) {
                    Some(diff_png) => ImagePairOutcome::Different { diff_png },
                    None => ImagePairOutcome::Unreadable,
                }
            }
        }
        DiffResult::DimensionMismatch { .. } => ImagePairOutcome::Unreadable,
    }
}

fn encode_png(data: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let mut output = Cursor::new(Vec::new());
    image::write_buffer_with_format(
        &mut output,
        data,
        width,
        height,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .ok()?;
    Some(output.into_inner())
}

fn to_image(rgba: image::RgbaImage) -> Image {
    let width = rgba.width();
    let height = rgba.height();
    Image {
        data: rgba.into_raw(),
        width,
        height,
    }
}

fn pad_image(image: Image, width: u32, height: u32) -> Image {
    if image.width == width && image.height == height {
        return image;
    }
    let mut padded = Image::new(width, height);
    let width_usize = width as usize;
    for y in 0..height as usize {
        for x in 0..width as usize {
            let index = (y * width_usize + x) * 4;
            if (x as u32) < image.width && (y as u32) < image.height {
                let source_index = (y * image.width as usize + x) * 4;
                padded.data[index..index + 4]
                    .copy_from_slice(&image.data[source_index..source_index + 4]);
            } else {
                padded.data[index + 3] = 64;
            }
        }
    }
    padded
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid_png(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
        let mut data = Vec::with_capacity(width as usize * height as usize * 4);
        for _ in 0..width * height {
            data.extend_from_slice(&color);
        }
        let mut output = Cursor::new(Vec::new());
        image::write_buffer_with_format(
            &mut output,
            &data,
            width,
            height,
            image::ColorType::Rgba8,
            image::ImageFormat::Png,
        )
        .unwrap();
        output.into_inner()
    }

    fn varied_png(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
        let mut data = Vec::with_capacity(width as usize * height as usize * 4);
        for y in 0..height {
            for x in 0..width {
                data.extend_from_slice(&[
                    color[0].wrapping_add(x as u8),
                    color[1].wrapping_add(y as u8),
                    color[2],
                    color[3],
                ]);
            }
        }
        let mut output = Cursor::new(Vec::new());
        image::write_buffer_with_format(
            &mut output,
            &data,
            width,
            height,
            image::ColorType::Rgba8,
            image::ImageFormat::Png,
        )
        .unwrap();
        output.into_inner()
    }

    #[test]
    fn classification_matches_the_desktop_set_rules() {
        let reference = vec![
            StoryDescriptor::new("same-size", false, true),
            StoryDescriptor::new("missing-reference", false, false),
            StoryDescriptor::new("skip", false, true),
            StoryDescriptor::new("removed", false, true),
        ];
        let test = vec![
            StoryDescriptor::new("same-size", false, true),
            StoryDescriptor::new("missing-reference", false, true),
            StoryDescriptor::new("skip", true, true),
            StoryDescriptor::new("added", false, true),
        ];

        let plan = classify_story_sets(&reference, &test);

        assert_eq!(plan.added, vec!["added"]);
        assert_eq!(plan.removed, vec!["removed"]);
        assert_eq!(plan.skip, vec!["skip"]);
        assert_eq!(plan.same, vec!["missing-reference"]);
        assert_eq!(plan.compare, vec!["same-size"]);
    }

    #[test]
    fn missing_test_image_is_same_under_the_unreadable_rule() {
        let reference = vec![StoryDescriptor::new("story", false, true)];
        let test = vec![StoryDescriptor::new("story", false, false)];

        let plan = classify_story_sets(&reference, &test);

        assert_eq!(plan.same, vec!["story"]);
        assert!(plan.compare.is_empty());
    }

    #[test]
    fn identical_images_are_identical() {
        let png = solid_png(8, 8, [20, 40, 60, 255]);

        assert_eq!(compare_image_pair(&png, &png), ImagePairOutcome::Identical);
    }

    #[test]
    fn different_images_return_a_png_diff() {
        let reference = varied_png(16, 16, [20, 40, 60, 255]);
        let test = varied_png(16, 16, [180, 40, 60, 255]);

        let ImagePairOutcome::Different { diff_png } = compare_image_pair(&reference, &test) else {
            panic!("expected a different image pair");
        };

        assert!(diff_png.starts_with(b"\x89PNG\r\n\x1a\n"));
        let decoded = image::load_from_memory_with_format(&diff_png, image::ImageFormat::Png)
            .unwrap()
            .into_rgba8();
        assert_eq!((decoded.width(), decoded.height()), (16, 16));
    }

    #[test]
    fn mismatched_dimensions_are_padded_before_comparing() {
        let reference = solid_png(8, 8, [20, 40, 60, 255]);
        let test = solid_png(16, 8, [20, 40, 60, 255]);

        assert!(matches!(
            compare_image_pair(&reference, &test),
            ImagePairOutcome::Different { .. } | ImagePairOutcome::Identical
        ));
    }

    #[test]
    fn undecodable_images_are_unreadable() {
        let valid = solid_png(8, 8, [20, 40, 60, 255]);

        assert_eq!(
            compare_image_pair(&valid, b"not a png"),
            ImagePairOutcome::Unreadable
        );
        assert_eq!(
            compare_image_pair(b"not a png", &valid),
            ImagePairOutcome::Unreadable
        );
    }
}
