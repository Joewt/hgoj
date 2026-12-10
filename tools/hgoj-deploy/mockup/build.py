#!/usr/bin/env python3
"""Assemble the self-contained HGOJ Deploy UI mockup."""
import pathlib

root = pathlib.Path(__file__).resolve().parent
css = root.joinpath("styles.css").read_text() + "\n" + root.joinpath("extra.css").read_text()
js = root.joinpath("app.js").read_text()
tpl = root.joinpath("index.template.html").read_text()
out = tpl.replace("/*__CSS__*/", css).replace("/*__JS__*/", js)
root.joinpath("index.html").write_text(out)
print("wrote", root / "index.html", len(out), "bytes")
