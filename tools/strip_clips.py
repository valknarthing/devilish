#!/usr/bin/env python3
"""Keeps skeleton and clips of a Meshy animation file and drops the repeated mesh and textures.

    python3 tools/strip_clips.py merged_animations.glb clips.glb
"""

import sys

from build_fighter import Glb, Writer

source, out = Glb(sys.argv[1]), Writer()
out.json["nodes"] = [{k: v for k, v in node.items() if k not in ("mesh", "skin")}
                     for node in source.json["nodes"]]
out.json["scenes"] = source.json["scenes"]
copies = {}
for animation in source.json["animations"]:
    for sampler in animation["samplers"]:
        for end in ("input", "output"):
            index = sampler[end]
            if index not in copies:
                copies[index] = out.array(source.array(index), end == "input")
            sampler[end] = copies[index]
    out.json["animations"].append(animation)
out.save(sys.argv[2])
