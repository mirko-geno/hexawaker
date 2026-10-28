#[macro_export]
macro_rules! debug_println {
    ($($arg:tt)*) => {
        #[cfg(debug_assertions)]
        println!($($arg)*);
    };
}

pub mod bedroom_yolo26n_cls {
    include!(concat!(env!("OUT_DIR"), "/model/bedroom_yolo26n-cls.rs"));
}
pub mod model;
pub mod camera;