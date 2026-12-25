#!/usr/bin/env python3
"""Extract the OpenGL ES 3.2 core entry points from Khronos' gl.xml into gles32.spec.

Usage: python3 spec/extract.py path/to/gl.xml > spec/gles32.spec

This only needs to be re-run to change the covered API. Day-to-day work edits nothing here:
`cargo run -p hul-gl-codegen` turns the committed .spec file into Rust.
"""
import re
import sys
import xml.etree.ElementTree as ET

SCALARS = {
    "GLenum": "u32", "GLbitfield": "u32", "GLuint": "u32", "GLint": "i32", "GLsizei": "i32",
    "GLfloat": "f32", "GLboolean": "u8", "GLubyte": "u8", "GLbyte": "i8", "GLshort": "i16",
    "GLushort": "u16", "GLint64": "i64", "GLuint64": "u64", "GLintptr": "isize",
    "GLsizeiptr": "isize", "GLsync": "sync", "void": "u8", "GLchar": "u8",
}

# gl.xml describes some lengths as COMPSIZE(...). These are the ones we can state precisely, as
# expressions over the other parameters (helpers live in hul-gl-proto::sizes).
LENGTHS = {
    ("glGetShaderiv", "params"): "1",
    ("glGetProgramiv", "params"): "sizes::program_param(pname)",
    ("glGetBufferParameteriv", "params"): "1",
    ("glGetBufferParameteri64v", "params"): "1",
    ("glGetRenderbufferParameteriv", "params"): "1",
    ("glGetFramebufferAttachmentParameteriv", "params"): "1",
    ("glGetQueryiv", "params"): "1",
    ("glGetQueryObjectuiv", "params"): "1",
    ("glGetFloatv", "data"): "sizes::state(pname)",
    ("glGetBooleanv", "data"): "sizes::state(pname)",
    ("glGetTexParameteriv", "params"): "sizes::tex_param(pname)",
    ("glGetTexParameterfv", "params"): "sizes::tex_param(pname)",
    ("glTexParameteriv", "params"): "sizes::tex_param(pname)",
    ("glTexParameterfv", "params"): "sizes::tex_param(pname)",
    ("glSamplerParameteriv", "param"): "sizes::tex_param(pname)",
    ("glSamplerParameterfv", "param"): "sizes::tex_param(pname)",
    ("glClearBufferiv", "value"): "sizes::clear_buffer(buffer)",
    ("glClearBufferuiv", "value"): "sizes::clear_buffer(buffer)",
    ("glClearBufferfv", "value"): "sizes::clear_buffer(buffer)",
    ("glGetVertexAttribfv", "params"): "sizes::vertex_attrib(pname)",
    ("glGetVertexAttribiv", "params"): "sizes::vertex_attrib(pname)",
}

# Need client-side state or a pointer we cannot size from the arguments: written by hand.
MANUAL = """glBindBuffer glBindVertexArray glDeleteBuffers glDeleteVertexArrays glPixelStorei
glEnableVertexAttribArray glDisableVertexAttribArray glVertexAttribPointer glDrawArrays
glDrawElements glShaderSource glGetString glGetStringi glGetIntegerv glTexImage2D glTexSubImage2D
glTexImage3D glTexSubImage3D glReadPixels glMapBufferRange glUnmapBuffer glFlushMappedBufferRange
glFlush glFinish""".split()


def main(path):
    root = ET.parse(path).getroot()
    wanted = set()
    for feature in root.findall("feature"):
        if feature.get("api") == "gles2":
            wanted |= {c.get("name") for c in feature.findall("require/command")}
    lines = []
    for command in root.find("commands"):
        proto = command.find("proto")
        name = proto.find("name").text
        if name not in wanted:
            continue
        head = "".join(proto.itertext())[: -len(name)].strip()
        ret = "void" if head == "void" else SCALARS.get(head.replace("const", "").strip(), "ptr")
        ok = ret != "ptr"
        params = []
        for p in command.findall("param"):
            pname = p.find("name").text
            text = "".join(p.itertext()).strip()
            ctype = re.sub(r"\s+", " ", text[: text.rfind(pname)]).strip()
            pname = {"type": "type_", "ref": "ref_"}.get(pname, pname)
            stars = ctype.count("*")
            base = ctype.replace("const", "").replace("*", "").replace("struct", "").strip()
            if stars == 0 and base not in SCALARS:  # callbacks
                ok = False
                params.append(f"{pname}:ptr")
                continue
            if stars == 0:
                params.append(f"{pname}:{SCALARS[base]}")
                continue
            length = LENGTHS.get((name, pname), p.get("len"))
            const = ctype.startswith("const")
            sized_by_arg = any(q.find("name").text == "length" for q in command.findall("param"))
            unsized = length is None or "COMPSIZE" in length
            if base == "GLchar" and const and stars == 1 and unsized and not sized_by_arg:
                params.append(f"{pname}:cstr")
                continue
            if stars > 1 or length is None or "COMPSIZE" in length or base == "GLsync":
                ok = False
                params.append(f"{pname}:ptr")
                continue
            params.append(f"{pname}:{'in' if const else 'out'}={SCALARS[base]}={length.replace(' ', '')}")
        kind = "manual" if name in MANUAL else ("auto" if ok else "unsupported")
        lines.append(" ".join([kind, name, ret, *params]))
    print("# OpenGL ES 3.2 core, extracted from Khronos gl.xml by spec/extract.py. Do not edit.")
    print("# kind name return param:type | param:cstr | param:in|out=element=length | param:ptr")
    print("\n".join(sorted(lines, key=lambda l: l.split()[1])))


main(sys.argv[1])
