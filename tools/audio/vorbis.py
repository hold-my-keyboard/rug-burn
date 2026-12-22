"""Ogg Vorbis through the reference library.

ffmpeg also writes Vorbis, but a file that is not a multiple of its block size comes back up to 128 samples longer
or shorter, which is a click in every loop. The reference encoder stores the exact length.
"""

import ctypes as c

import numpy as np

_ogg = c.CDLL("libogg.so.0")
_vorbis = c.CDLL("libvorbis.so.0")
_encoder = c.CDLL("libvorbisenc.so.2")
_reader = c.CDLL("libvorbisfile.so.3")


class _Page(c.Structure):
    _fields_ = [("header", c.c_void_p), ("header_len", c.c_long), ("body", c.c_void_p), ("body_len", c.c_long)]


class _Packet(c.Structure):
    _fields_ = [
        ("packet", c.c_void_p),
        ("bytes", c.c_long),
        ("first", c.c_long),
        ("last", c.c_long),
        ("granule", c.c_int64),
        ("number", c.c_int64),
    ]


_vorbis.vorbis_analysis_buffer.restype = c.POINTER(c.POINTER(c.c_float))
_encoder.vorbis_encode_init_vbr.argtypes = [c.c_void_p, c.c_long, c.c_long, c.c_float]
_reader.ov_pcm_total.restype = c.c_int64
_reader.ov_read_float.restype = c.c_long
_reader.ov_info.restype = c.POINTER(c.c_int)


def _room():
    """Space for a struct of the library whose fields do not matter here."""
    return c.create_string_buffer(4096)


def _ok(code, what):
    if code != 0:
        raise OSError(f"{what}: error {code}")


def write(path, x, rate, quality):
    """x is [channels, samples] in -1..1, quality 0..10."""
    info, comment, state, block, stream = _room(), _room(), _room(), _room(), _room()
    _vorbis.vorbis_info_init(info)
    _ok(_encoder.vorbis_encode_init_vbr(info, x.shape[0], rate, quality / 10), "encoder")
    _vorbis.vorbis_comment_init(comment)
    _ok(_vorbis.vorbis_analysis_init(state, info), "analysis")
    _ok(_vorbis.vorbis_block_init(state, block), "block")
    # A fixed serial number: the same sound always gives the same file.
    _ok(_ogg.ogg_stream_init(stream, 1), "stream")
    page, packet = _Page(), _Packet()
    out = []

    def pages(take):
        while take(stream, c.byref(page)):
            out.append(c.string_at(page.header, page.header_len) + c.string_at(page.body, page.body_len))

    heads = [_Packet(), _Packet(), _Packet()]
    _ok(_vorbis.vorbis_analysis_headerout(state, comment, *(c.byref(h) for h in heads)), "header")
    for head in heads:
        _ogg.ogg_stream_packetin(stream, c.byref(head))
    pages(_ogg.ogg_stream_flush)

    data = np.ascontiguousarray(x, dtype=np.float32)
    for start in range(0, data.shape[1] + 1024, 1024):
        part = data[:, start : start + 1024]
        count = part.shape[1]
        if count:
            room = _vorbis.vorbis_analysis_buffer(state, count)
            for channel in range(data.shape[0]):
                np.ctypeslib.as_array(room[channel], (count,))[:] = part[channel]
        _ok(_vorbis.vorbis_analysis_wrote(state, count), "samples")
        while _vorbis.vorbis_analysis_blockout(state, block) == 1:
            _ok(_vorbis.vorbis_analysis(block, None), "block")
            _vorbis.vorbis_bitrate_addblock(block)
            while _vorbis.vorbis_bitrate_flushpacket(state, c.byref(packet)):
                _ogg.ogg_stream_packetin(stream, c.byref(packet))
                pages(_ogg.ogg_stream_pageout)
        if not count:
            break
    pages(_ogg.ogg_stream_flush)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(b"".join(out))
    _ogg.ogg_stream_clear(stream)
    _vorbis.vorbis_block_clear(block)
    _vorbis.vorbis_dsp_clear(state)
    _vorbis.vorbis_comment_clear(comment)
    _vorbis.vorbis_info_clear(info)


def read(path):
    """[channels, samples] of a file."""
    file = _room()
    _ok(_reader.ov_fopen(str(path).encode(), file), str(path))
    total = _reader.ov_pcm_total(file, -1)
    channels = _reader.ov_info(file, -1)[1]
    out = np.zeros((channels, total))
    planes, section, at = c.POINTER(c.POINTER(c.c_float))(), c.c_int(), 0
    while (count := _reader.ov_read_float(file, c.byref(planes), 4096, c.byref(section))) > 0:
        for channel in range(channels):
            out[channel, at : at + count] = np.ctypeslib.as_array(planes[channel], (count,))
        at += count
    _reader.ov_clear(file)
    if at != total:
        raise OSError(f"{path}: {at} of {total} samples")
    return out
