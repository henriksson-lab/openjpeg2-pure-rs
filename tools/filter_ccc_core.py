#!/usr/bin/env python3
"""Filter a CCC report to the default OpenJPEG libopenjp2 core scope."""

import json
import sys


CORE_FILES = {
    "openjpeg/src/lib/openjp2/bio.c",
    "openjpeg/src/lib/openjp2/bio.h",
    "openjpeg/src/lib/openjp2/cio.c",
    "openjpeg/src/lib/openjp2/cio.h",
    "openjpeg/src/lib/openjp2/dwt.c",
    "openjpeg/src/lib/openjp2/dwt.h",
    "openjpeg/src/lib/openjp2/event.c",
    "openjpeg/src/lib/openjp2/event.h",
    "openjpeg/src/lib/openjp2/function_list.c",
    "openjpeg/src/lib/openjp2/function_list.h",
    "openjpeg/src/lib/openjp2/ht_dec.c",
    "openjpeg/src/lib/openjp2/image.c",
    "openjpeg/src/lib/openjp2/image.h",
    "openjpeg/src/lib/openjp2/invert.c",
    "openjpeg/src/lib/openjp2/invert.h",
    "openjpeg/src/lib/openjp2/j2k.c",
    "openjpeg/src/lib/openjp2/j2k.h",
    "openjpeg/src/lib/openjp2/jp2.c",
    "openjpeg/src/lib/openjp2/jp2.h",
    "openjpeg/src/lib/openjp2/mct.c",
    "openjpeg/src/lib/openjp2/mct.h",
    "openjpeg/src/lib/openjp2/mqc.c",
    "openjpeg/src/lib/openjp2/mqc.h",
    "openjpeg/src/lib/openjp2/mqc_inl.h",
    "openjpeg/src/lib/openjp2/openjpeg.c",
    "openjpeg/src/lib/openjp2/openjpeg.h",
    "openjpeg/src/lib/openjp2/opj_clock.c",
    "openjpeg/src/lib/openjp2/opj_clock.h",
    "openjpeg/src/lib/openjp2/opj_codec.h",
    "openjpeg/src/lib/openjp2/opj_includes.h",
    "openjpeg/src/lib/openjp2/opj_intmath.h",
    "openjpeg/src/lib/openjp2/opj_malloc.c",
    "openjpeg/src/lib/openjp2/opj_malloc.h",
    "openjpeg/src/lib/openjp2/pi.c",
    "openjpeg/src/lib/openjp2/pi.h",
    "openjpeg/src/lib/openjp2/sparse_array.c",
    "openjpeg/src/lib/openjp2/sparse_array.h",
    "openjpeg/src/lib/openjp2/t1.c",
    "openjpeg/src/lib/openjp2/t1.h",
    "openjpeg/src/lib/openjp2/t2.c",
    "openjpeg/src/lib/openjp2/t2.h",
    "openjpeg/src/lib/openjp2/tcd.c",
    "openjpeg/src/lib/openjp2/tcd.h",
    "openjpeg/src/lib/openjp2/tgt.c",
    "openjpeg/src/lib/openjp2/tgt.h",
    "openjpeg/src/lib/openjp2/thread.c",
    "openjpeg/src/lib/openjp2/thread.h",
}


def main() -> int:
    if len(sys.argv) != 3:
        print("usage: tools/filter_ccc_core.py <input.json> <output.json>", file=sys.stderr)
        return 2

    with open(sys.argv[1], "r", encoding="utf-8") as handle:
        report = json.load(handle)

    report["source_file"] = "openjpeg/src/lib/openjp2 default OPENJPEG_SRCS core"
    report["functions"] = [
        item
        for item in report.get("functions", [])
        if item.get("location", {}).get("file") in CORE_FILES
    ]
    report["structs"] = [
        item
        for item in report.get("structs", [])
        if item.get("location", {}).get("file") in CORE_FILES
    ]

    with open(sys.argv[2], "w", encoding="utf-8") as handle:
        json.dump(report, handle)
        handle.write("\n")

    print(
        f"wrote {sys.argv[2]} ({len(report['functions'])} functions, "
        f"{len(report['structs'])} structs)"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
