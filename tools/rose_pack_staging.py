"""Stage only the two address variants of referenced, bounded Rose clips."""
from contextlib import ExitStack
import os
import re
import stat

MAX_CLIP = 256 * 1024
MAX_VOICE = 28 * 1024 * 1024


def stage_clips(dialogue, source, dest):
    paths = set()
    for pool in dialogue['lines'].values():
        for line in pool:
            if 'audio' not in line:
                continue
            for address, folder in [('anh', 'anh'), ('chị', 'chi')]:
                clip = line['audio'][address]
                if not isinstance(clip, str) or not re.fullmatch(r'voice/' + folder + r'/[a-z0-9][a-z0-9_-]{0,63}\.mp3', clip):
                    raise ValueError('invalid Rose audio path')
                paths.add(clip)
    remaining = MAX_VOICE
    dir_flags = os.O_RDONLY | os.O_NOFOLLOW | os.O_DIRECTORY
    for clip in sorted(paths):
        with ExitStack() as stack:
            def directory(path, dir_fd=None):
                fd = os.open(path, dir_flags, dir_fd=dir_fd)
                stack.callback(os.close, fd)
                return fd

            voice, address, name = clip.split('/')
            parent = directory(address, directory(voice, directory(source)))
            fd = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=parent)
            with os.fdopen(fd, 'rb') as file:
                if not stat.S_ISREG(os.fstat(file.fileno()).st_mode):
                    raise ValueError('Rose clip is not a regular file')
                limit = min(remaining, MAX_CLIP)
                data = file.read(limit + 1)
                if len(data) > limit:
                    raise ValueError('Rose clip exceeds the clip or pack limit')
        remaining -= len(data)
        target = dest / clip
        target.parent.mkdir(parents=True, exist_ok=True)
        with target.open('xb') as file:
            file.write(data)
