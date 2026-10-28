use burn::prelude::*;
use image::{DynamicImage, imageops::FilterType};
use crate::bedroom_yolo26n_cls;

/// Must match the `--imgsz` used in train.py.
const IMGSZ: u32 = 224;


/// Ordered like the model output: alphabetical dataset folder names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    LayingPerson,
    NoPerson,
    SittingPerson,
    SleepingPerson,
}

const CLASSES: [Class; 4] = [
    Class::LayingPerson,
    Class::NoPerson,
    Class::SittingPerson,
    Class::SleepingPerson,
];


#[derive(Debug)]
pub struct Prediction {
    pub class: Class,
    pub confidence: f32,
}


fn adapt_image<B: Backend>(device: &B::Device, image: DynamicImage) -> Tensor<B, 4> {
    // Resize shortest side and center crop, like Ultralytics classification preprocessing
    let image = image.resize_to_fill(IMGSZ, IMGSZ, FilterType::Triangle).to_rgb8();

    // Convert HWC [IMGSZ, IMGSZ, 3] -> CHW [3, IMGSZ, IMGSZ]
    let mut input = Vec::with_capacity((3 * IMGSZ * IMGSZ) as usize);

    for channel in 0..3 {
        for y in 0..IMGSZ {
            for x in 0..IMGSZ {
                let pixel = image.get_pixel(x, y);
                input.push(pixel[channel] as f32 / 255.0);
            }
        }
    }

    Tensor::<B, 1>::from_floats(input.as_slice(), device)
        .reshape([1, 3, IMGSZ as usize, IMGSZ as usize])
}


pub fn classify<B: Backend>(
    device: &B::Device,
    model: &bedroom_yolo26n_cls::Model<B>,
    image: DynamicImage,
) -> Prediction {
    let output = model.forward(adapt_image(device, image));
    debug_println!("Output shape: {:?}", output.dims());

    // Output is already softmaxed: [1, num_classes]
    let data = output.into_data();
    let probabilities = data.as_slice::<f32>().unwrap();

    let (index, &confidence) = probabilities
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .unwrap();

    Prediction { class: CLASSES[index], confidence }
}
