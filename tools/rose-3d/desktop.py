"""Run python tools/rose-3d/desktop.py [--check] with NumPy, Pillow and g++."""
import ctypes as ct
import io
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

import numpy as np
from PIL import Image

SOURCE = Path("/home/workspace/rose_3d/outputs/ROSE_DELIVERY")
OUTPUT = Path(__file__).resolve().parents[2] / "apps/desktop/src/rose3d/rose-desktop.glb"
CHANNELS = """blinkL blinkR joyEyeL joyEyeR eyeWide eyeAngry eyeSad eyeRelax
browUp browAngry browSad browJoy a i u e o mouthSmile mouthHappy mouthSad mouthAngry mouthPout""".split()


def read(path):
    raw = path.read_bytes()
    magic, version, size, length, kind = struct.unpack_from("<4sIII4s", raw)
    assert (magic, version, size, kind) == (b"glTF", 2, len(raw), b"JSON")
    doc = json.loads(raw[20:20 + length])
    count, kind = struct.unpack_from("<I4s", raw, 20 + length)
    binary = memoryview(raw)[28 + length:]
    assert kind == b"BIN\0" and count == len(binary) == doc["buffers"][0]["byteLength"]
    views = []
    for view in doc["bufferViews"]:
        start, n = view["byteOffset"], view["byteLength"]
        assert start % 4 == 0 and start + n <= count and "byteStride" not in view
        views.append(binary[start:start + n])
    return doc, views


def array(doc, views, index):
    acc = doc["accessors"][index]
    dtype = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}[acc["componentType"]]
    width = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}[acc["type"]]
    return np.frombuffer(views[acc["bufferView"]], dtype).reshape(acc["count"], width)


def check(path):
    doc, views = read(path)
    skin, = doc["skins"]
    assert len(set(skin["joints"])) == len(skin["joints"]) == 98
    assert all(0 <= j < len(doc["nodes"]) for j in skin["joints"])
    values = [array(doc, views, i) for i in range(len(doc["accessors"]))]
    assert all(np.isfinite(v).all() for v in values)
    assert values[skin["inverseBindMatrices"]].shape == (98, 16)
    linked = [n["mesh"] for n in doc["nodes"] if n.get("skin") == 0]
    assert sorted(linked) == list(range(len(doc["meshes"])))
    assert doc["meshes"][0]["extras"]["targetNames"] == CHANNELS
    triangles = hair = rgba = 0
    for mesh in doc["meshes"]:
        p, = mesh["primitives"]
        attr = p["attributes"]
        n = len(values[attr["POSITION"]])
        indices = values[p["indices"]]
        assert len(indices) % 3 == 0 and indices.max() < n
        triangles += len(indices) // 3
        if mesh["name"].startswith("Hair"):
            hair += len(indices) // 3
        names = mesh.get("extras", {}).get("targetNames", [])
        targets = p.get("targets", [])
        assert len(names) == len(targets) and set(names) <= set(CHANNELS)
        assert all(len(values[i]) == n for group in [attr, *targets] for i in group.values())
        assert values[attr["JOINTS_0"]].max() < 98
        weights = values[attr["WEIGHTS_0"]]
        if weights.dtype == "u1":
            assert doc["accessors"][attr["WEIGHTS_0"]]["normalized"]
            assert np.all((weights == 0) | (weights == 255)) and np.all(weights.sum(axis=1) == 255)
        else:
            assert weights.min() >= 0 and np.allclose(weights.sum(axis=1), 1)
    assert len(doc["images"]) == 9
    for image in doc["images"]:
        with Image.open(io.BytesIO(views[image["bufferView"]])) as im:
            im.load()
            assert im.format == "JPEG" and image["mimeType"] == "image/jpeg"
            rgba += im.width * im.height * 4
    print(f"{path.name}: {path.stat().st_size:,} bytes, {triangles:,} triangles "
          f"({hair:,} hair), {rgba / 2**20:.2f} MiB decoded RGBA8")
    return doc, views


# Spend most of the detail on the face, fingers, glasses and silhouette.
BUDGET = {
    "Face_Skin": 13500, "Eyelashes": 3500,
    "Eye_R": 950, "Eye_L": 950, "Eye_Shade_R": 650, "Eye_Shade_L": 650,
    "Hair": 26000, "Hair_Back": 3500, "Hair_Back_Fade": 1600,
    "Hair_Sheet": 7200, "Hair_Fringe": 1000, "Hair_Wisps": 4500,
    "Shorts": 1000, "Body_Skin": 13500, "Dress_Bodice": 1200, "Dress_Trim": 1700,
    "Dress_Straps": 900, "Dress_Skirt": 5000, "Arm_Bands": 1000, "Sandals": 2600,
    "Sandal_Buckles": 380, "Dress_Pearl": 220, "Ears": 1900, "Necklace": 1700,
    "Necklace_Pearl": 170, "Earring_Pearls": 380, "Glasses_Frame": 2400, "Glasses_Lens": 650,
}


def simplify(doc, views, library):
    reduce = ct.CDLL(str(library)).meshopt_simplifyWithAttributes
    ptr, size = ct.c_void_p, ct.c_size_t
    reduce.argtypes = [ptr, ptr, size, ptr, size, size, ptr, size, ptr, size,
                       ptr, size, ct.c_float, ct.c_uint, ptr]
    reduce.restype = size
    for mesh in doc["meshes"]:
        name = mesh["name"]
        if name not in BUDGET:
            continue
        p, = mesh["primitives"]
        attr = {k: array(doc, views, i) for k, i in p["attributes"].items()}
        pos = attr["POSITION"]
        indices = array(doc, views, p["indices"])
        assert indices.dtype == "<u4" and pos.dtype == "<f4" and pos.shape[1] == 3
        if name in ("Hair", "Hair_Wisps"):
            # v19 emits each fine strand contiguously. Keep whole tubes with fading tips.
            faces = indices.reshape(-1, 3)
            last = np.maximum.accumulate(faces.max(axis=1))
            first = np.minimum.accumulate(faces.min(axis=1)[::-1])[::-1]
            strand = np.cumsum(np.r_[False, last[:-1] < first[1:]])
        if name == "Hair_Wisps":
            assert strand[-1] == 1484
            step = round(len(faces) / BUDGET[name])
            out = faces[strand % step == 0].ravel()
        else:
            # The v19 generator weights normals, UVs and RGBA to preserve shading and fades.
            features = [attr["NORMAL"] * .25]
            if "TEXCOORD_0" in attr:
                features.append(attr["TEXCOORD_0"] * 2)
            if "COLOR_0" in attr:
                features.append(attr["COLOR_0"] / 65535 * [.6, .6, .6, .8])
            features = np.column_stack(features).astype("<f4")
            weights = np.full(features.shape[1], .01 if name == "Sandals" else 1, dtype="<f4")
            out = np.empty_like(indices)
            lock = None
            if name == "Hair":
                # Preserve the entire contour of locks that reach the crown.
                high = pos[faces, 1].max(axis=1) > 1.06
                lock = np.zeros(len(pos), dtype="u1")
                lock[faces[np.isin(strand, strand[high])]] = 1
            length = reduce(out.ctypes.data, indices.ctypes.data, len(indices), pos.ctypes.data,
                            len(pos), 12, features.ctypes.data, features.strides[0],
                            weights.ctypes.data, len(weights), lock.ctypes.data if lock is not None else None,
                            3 * BUDGET[name], 1, 0, None)
            out = out[:length, 0]
            if name == "Hair":
                # Hair is double-sided, so coincident reverse faces are redundant.
                faces = out.reshape(-1, 3)
                _, first = np.unique(np.sort(faces, axis=1), axis=0, return_index=True)
                out = faces[np.sort(first)].ravel()
        subset(doc, views, p, out)


def subset(doc, views, p, out):
    keep, remap = np.unique(out, return_inverse=True)
    for i in [p["indices"], *(i for group in [p["attributes"], *p.get("targets", [])]
                              for i in group.values())]:
        acc = doc["accessors"][i]
        if i == p["indices"]:
            assert len(keep) <= 65535
            values = remap.astype("<u2")
            acc["componentType"] = 5123
        else:
            values = array(doc, views, i)[keep]
        views[acc["bufferView"]] = values.tobytes()
        acc["count"] = len(values)
        if "min" in acc:
            acc["min"], acc["max"] = values.min(axis=0).tolist(), values.max(axis=0).tolist()


def split_face(doc, views):
    # Three.js allocates one RGBA32F texel per vertex per expression, even for zero deltas.
    face, = doc["meshes"][0]["primitives"]
    moved = np.zeros(doc["accessors"][face["attributes"]["POSITION"]]["count"], dtype=bool)
    for target in face["targets"]:
        moved |= np.any(array(doc, views, target["POSITION"]) != 0, axis=1)
    triangles = array(doc, views, face["indices"]).reshape(-1, 3)
    active = moved[triangles].any(axis=1)

    def duplicate(i):
        acc = doc["accessors"][i].copy()
        view = acc["bufferView"]
        acc["bufferView"] = len(views)
        views.append(views[view])
        doc["bufferViews"].append(doc["bufferViews"][view].copy())
        doc["accessors"].append(acc)
        return len(doc["accessors"]) - 1

    fixed = {"attributes": {k: duplicate(i) for k, i in face["attributes"].items()},
             "indices": duplicate(face["indices"]), "material": face["material"]}
    doc["scenes"][0]["nodes"].append(len(doc["nodes"]))
    doc["nodes"].append({"name": "Face_Static", "mesh": len(doc["meshes"]), "skin": 0})
    doc["meshes"].append({"name": "Face_Static", "primitives": [fixed]})
    subset(doc, views, fixed, triangles[~active].ravel())
    subset(doc, views, face, triangles[active].ravel())


def trim(doc, views):
    split_face(doc, views)
    # Each v19 accessor has a dedicated view. Repack only those used by the shader.
    accessors, descriptors, chunks = [], [], []

    def keep_view(entry):
        i = entry["bufferView"]
        entry["bufferView"] = len(chunks)
        descriptors.append(doc["bufferViews"][i])
        chunks.append(views[i])

    def keep(group, key):
        acc = doc["accessors"][group[key]]
        if key in ("JOINTS_0", "WEIGHTS_0"):
            values = array(doc, views, group[key])
            if key == "JOINTS_0":
                assert values.max() <= 255
                views[acc["bufferView"]] = values.astype("u1").tobytes()
                acc["componentType"] = 5121
            elif np.all((values == 0) | (values == 1)):
                views[acc["bufferView"]] = (values * 255).astype("u1").tobytes()
                acc.update(componentType=5121, normalized=True)
        group[key] = len(accessors)
        accessors.append(acc)
        keep_view(acc)

    for mesh in doc["meshes"]:
        p, = mesh["primitives"]
        mat = doc["materials"][p["material"]]
        if "baseColorTexture" not in mat["pbrMetallicRoughness"]:
            p["attributes"].pop("TEXCOORD_0", None)
        for group in [p["attributes"], *p.get("targets", [])]:
            if "KHR_materials_unlit" in mat.get("extensions", {}):
                del group["NORMAL"]
            for key in group:
                keep(group, key)
        keep(p, "indices")
    keep(doc["skins"][0], "inverseBindMatrices")
    for image in doc["images"]:
        keep_view(image)
    doc["accessors"], doc["bufferViews"] = accessors, descriptors
    return chunks


def build(doc, views):
    with tempfile.TemporaryDirectory() as work:
        src = SOURCE / "ma_nguon/third_party"
        lib = Path(work) / "meshopt.so"
        subprocess.run(["g++", "-O2", "-shared", "-fPIC", src / "simplifier.cpp",
                        src / "allocator.cpp", "-o", lib], check=True)
        simplify(doc, views, lib)
    views = trim(doc, views)
    for image in doc["images"]:
        i = image["bufferView"]
        with Image.open(io.BytesIO(views[i])) as im:
            resized = im.resize((im.width // 4, im.height // 4), Image.Resampling.LANCZOS)
            buffer = io.BytesIO()
            resized.save(buffer, "JPEG", quality=95, subsampling=0, optimize=True)
            views[i] = buffer.getvalue()
    binary = bytearray()
    for view, chunk in zip(doc["bufferViews"], views, strict=True):
        view.update(byteOffset=len(binary), byteLength=len(chunk))
        binary.extend(chunk)
        binary.extend(bytes(-len(binary) % 4))
    doc["buffers"][0]["byteLength"] = len(binary)
    header = json.dumps(doc, separators=(",", ":")).encode()
    header += b" " * (-len(header) % 4)
    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    OUTPUT.write_bytes(struct.pack("<4sIII4s", b"glTF", 2, 28 + len(header) + len(binary),
                                   len(header), b"JSON") + header
                       + struct.pack("<I4s", len(binary), b"BIN\0") + binary)


if __name__ == "__main__":
    if sys.argv[1:] not in ([], ["--check"]):
        sys.exit(__doc__)
    source, chunks = check(SOURCE / "ROSE_nhe.glb")
    if len(sys.argv) == 1:
        build(source, chunks)
    else:
        trim(source, chunks)
    result, _ = check(OUTPUT)
    for key in ("asset", "skins", "nodes", "meshes", "materials", "textures", "images"):
        assert source[key] == result[key], key
