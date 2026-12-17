"""List nested Git checkouts without following directory reparse points."""
import json
import os
import queue
import sys
import threading


def find_repositories(root):
    pending = queue.Queue()
    pending.put(os.path.abspath(root))
    found = []
    errors = []
    stopped = threading.Event()

    def worker():
        while True:
            path = pending.get()
            try:
                if path is None:
                    return
                if stopped.is_set():
                    continue
                with os.scandir(path) as entries:
                    for entry in entries:
                        if entry.name.lower() == ".git":
                            if path != os.path.abspath(root):
                                found.append(path)
                            continue
                        if entry.is_symlink():
                            if entry.is_dir():
                                raise OSError("Cannot inspect linked directory " + entry.path)
                            continue
                        if entry.is_dir(follow_symlinks=False):
                            attributes = getattr(entry.stat(follow_symlinks=False), "st_file_attributes", 0)
                            if attributes & 0x400:
                                raise OSError("Cannot inspect linked directory " + entry.path)
                            pending.put(entry.path)
            except OSError as error:
                errors.append(str(error))
                stopped.set()
            finally:
                pending.task_done()

    workers = [threading.Thread(target=worker) for _ in range(12)]
    for thread in workers:
        thread.start()
    pending.join()
    for _ in workers:
        pending.put(None)
    for thread in workers:
        thread.join()
    if errors:
        raise OSError(errors[0])
    return sorted(found)


if __name__ == "__main__":
    try:
        print(json.dumps(find_repositories(sys.argv[1])))
    except (OSError, IndexError) as error:
        print(str(error), file=sys.stderr)
        sys.exit(1)
