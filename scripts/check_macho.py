"""Check embedded ad-hoc code directory hashes. This does not test Gatekeeper."""
import hashlib
import struct


def verify_slice(data):
    magic, = struct.unpack_from('<I', data)
    assert magic == 0xfeedfacf
    pos = 32
    for _ in range(struct.unpack_from('<I', data, 16)[0]):
        cmd, size = struct.unpack_from('<II', data, pos)
        if cmd == 0x1d:
            offset, length = struct.unpack_from('<II', data, pos + 8)
            break
        pos += size
    else:
        raise ValueError('Missing signature')
    sig = data[offset:offset+length]
    magic, size, count = struct.unpack_from('>III', sig)
    assert magic == 0xfade0cc0 and size <= length
    slots = dict(struct.unpack_from('>II', sig, 12 + i*8) for i in range(count))
    cd = sig[slots[0]:]
    magic, size, version, flags, hashes, ident, special, pages, limit = struct.unpack_from('>9I', cd)
    assert magic == 0xfade0c02 and flags & 2 and limit == offset
    width, algorithm, _, shift = struct.unpack_from('4B', cd, 36)
    assert algorithm == 2 and width == 32
    page = 1 << shift
    assert pages == (limit + page - 1) // page
    for i in range(pages):
        digest = hashlib.sha256(data[i*page:min(limit, (i+1)*page)]).digest()
        assert digest == cd[hashes+i*width:hashes+(i+1)*width]


def verify_binary(path):
    data = path.read_bytes()
    if data[:4] == bytes.fromhex('cafebabe'):
        assert struct.unpack_from('>I', data, 4)[0] == 2
        for i in range(2):
            cpu, _, offset, size, alignment = struct.unpack_from('>5I', data, 8 + 20*i)
            assert offset % (1 << alignment) == 0
            assert cpu == struct.unpack_from('<I', data, offset + 4)[0]
            verify_slice(data[offset:offset+size])
    else:
        verify_slice(data)
