"""Fine-tune a YOLO classifier on dataset/bedroom and export it to ONNX.

Usage: python train.py [--imgsz 224] [--epochs 100] [--batch 16] [--device 0]
"""
import argparse
import shutil
from pathlib import Path

from ultralytics import YOLO

DATA = Path("dataset/bedroom")
OUTPUT = Path("model/bedroom_yolo26n-cls.onnx")

parser = argparse.ArgumentParser()
parser.add_argument("--imgsz", type=int, default=224)
parser.add_argument("--epochs", type=int, default=100)
parser.add_argument("--batch", type=int, default=16)
parser.add_argument("--device", default=None, help="e.g. 0 for GPU, cpu; auto if omitted")
args = parser.parse_args()

model = YOLO("yolo26n-cls.pt")
model.train(
    data=str(DATA.resolve()),
    epochs=args.epochs,
    imgsz=args.imgsz,
    batch=args.batch,
    patience=15,
    device=args.device,
    project=str(Path("runs").resolve()),
    name=f"bedroom-cls-{args.imgsz}",
    exist_ok=True,
)

best = YOLO(model.trainer.best)
if (DATA / "test").exists():
    best.val(data=str(DATA.resolve()), split="test", imgsz=args.imgsz, device=args.device)

onnx = best.export(format="onnx", imgsz=args.imgsz, opset=17, simplify=True)
shutil.copy(onnx, OUTPUT)

print(f"classes: {best.names}")
print(f"saved {OUTPUT}")
