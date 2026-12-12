"""Take photos and save them as YOLO classification samples.

Usage: python capture.py
  Asks for a class, saves a photo to dataset/bedroom/<class>/, and repeats.
  Press Ctrl+C or Ctrl+D to stop.
"""
from datetime import datetime
from pathlib import Path

import cv2

CLASSES = ["no-person", "sleeping-person", "sitting-person", "laying-person"]
ROOT = Path("dataset/bedroom")


def connect_camera():
    cam = cv2.VideoCapture(1, cv2.CAP_V4L2)
    assert cam.isOpened(), "failed to open camera"
    cam.set(cv2.CAP_PROP_FOURCC, cv2.VideoWriter_fourcc(*"MJPG"))
    cam.set(cv2.CAP_PROP_FRAME_WIDTH, 480)
    cam.set(cv2.CAP_PROP_FRAME_HEIGHT, 480)
    cam.read()
    return cam


def get_valid_input():
    choices = {str(i): name for i, name in enumerate(CLASSES, 1)}
    for number, name in choices.items():
        print(f"{number}. {name}")

    while (choice := input("class: ").strip()) not in choices:
        print(f"invalid class: enter a number from 1 to {len(CLASSES)}")
    return choices[choice]


def save_class_image(cam, label):
    for _ in range(10):  # drop frames buffered during input, let auto-exposure settle
        ok, frame = cam.read()
    assert ok, "failed to read from camera"

    out = ROOT / label
    out.mkdir(parents=True, exist_ok=True)

    path = out / f"{datetime.now():%Y%m%d-%H%M%S-%f}.jpg"
    cv2.imwrite(str(path), frame)

    print(f"saved {path}")


def main():
    cam = connect_camera()
    try:
        while True:
            label = get_valid_input()
            save_class_image(cam, label)
    except (KeyboardInterrupt, EOFError):
        print()
    finally:
        cam.release()


if __name__ == "__main__":
    main()
