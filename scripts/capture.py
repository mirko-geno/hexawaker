"""Take one photo and save it as a YOLO classification sample.

Usage: python capture.py <class> [split]
  class: no-person | sleeping-person | sitting-person | laying-person
  split: train | val | test (default: train)
"""
import sys
from datetime import datetime
from pathlib import Path

import cv2

CLASSES = ["no-person", "sleeping-person", "sitting-person", "laying-person"]
ROOT = Path("dataset/bedroom")

label = sys.argv[1]
split = sys.argv[2] if len(sys.argv) > 2 else "train"
assert label in CLASSES, f"unknown class: {label}"

cam = cv2.VideoCapture(0)
cam.set(cv2.CAP_PROP_FOURCC, cv2.VideoWriter_fourcc(*"MJPG"))
cam.set(cv2.CAP_PROP_FRAME_WIDTH, 640)
cam.set(cv2.CAP_PROP_FRAME_HEIGHT, 640)

for _ in range(10):  # let auto-exposure settle
    ok, frame = cam.read()
cam.release()
assert ok, "failed to read from camera"

out = ROOT / split / label
out.mkdir(parents=True, exist_ok=True)

path = out / f"{datetime.now():%Y%m%d-%H%M%S-%f}.jpg"
cv2.imwrite(str(path), frame)

print(f"saved {path}")
