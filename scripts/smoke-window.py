#!/usr/bin/env python3
"""Launch the native window on an isolated X display and capture its home screen."""
import argparse
import ctypes as C
import os
from pathlib import Path
import select
import subprocess
import time


def window_id(display):
    lib = C.CDLL('libX11.so.6')
    lib.XOpenDisplay.argtypes = [C.c_char_p]
    lib.XOpenDisplay.restype = C.c_void_p
    lib.XDefaultRootWindow.argtypes = [C.c_void_p]
    lib.XDefaultRootWindow.restype = C.c_ulong
    lib.XQueryTree.argtypes = [C.c_void_p, C.c_ulong, C.POINTER(C.c_ulong), C.POINTER(C.c_ulong), C.POINTER(C.POINTER(C.c_ulong)), C.POINTER(C.c_uint)]
    lib.XFetchName.argtypes = [C.c_void_p, C.c_ulong, C.POINTER(C.c_char_p)]
    lib.XFree.argtypes = [C.c_void_p]
    lib.XCloseDisplay.argtypes = [C.c_void_p]
    connection = lib.XOpenDisplay(display.encode())
    if not connection:
        return None
    root, parent, count = C.c_ulong(), C.c_ulong(), C.c_uint()
    children = C.POINTER(C.c_ulong)()
    try:
        lib.XQueryTree(connection, lib.XDefaultRootWindow(connection), C.byref(root), C.byref(parent), C.byref(children), C.byref(count))
        for i in range(count.value):
            name = C.c_char_p()
            lib.XFetchName(connection, children[i], C.byref(name))
            match = bool(name.value and name.value.startswith(b'Pliego'))
            if name:
                lib.XFree(name)
            if match:
                return hex(children[i])
    finally:
        if children:
            lib.XFree(children)
        lib.XCloseDisplay(connection)
    return None


def click_in_test_display(display, window, point):
    """Click the private test window, never the user's active desktop."""
    x11 = C.CDLL('libX11.so.6')
    x11.XOpenDisplay.argtypes = [C.c_char_p]
    x11.XOpenDisplay.restype = C.c_void_p
    x11.XDefaultRootWindow.argtypes = [C.c_void_p]
    x11.XDefaultRootWindow.restype = C.c_ulong
    x11.XTranslateCoordinates.argtypes = [C.c_void_p, C.c_ulong, C.c_ulong, C.c_int, C.c_int, C.POINTER(C.c_int), C.POINTER(C.c_int), C.POINTER(C.c_ulong)]
    x11.XFlush.argtypes = [C.c_void_p]
    x11.XCloseDisplay.argtypes = [C.c_void_p]
    xtst = C.CDLL('libXtst.so.6')
    xtst.XTestFakeMotionEvent.argtypes = [C.c_void_p, C.c_int, C.c_int, C.c_int, C.c_ulong]
    xtst.XTestFakeButtonEvent.argtypes = [C.c_void_p, C.c_uint, C.c_int, C.c_ulong]
    conn = x11.XOpenDisplay(display.encode())
    if not conn:
        raise RuntimeError('No se pudo conectar a la pantalla de prueba')
    try:
        x, y, child = C.c_int(), C.c_int(), C.c_ulong()
        ok = x11.XTranslateCoordinates(conn, int(window, 16), x11.XDefaultRootWindow(conn), *point, C.byref(x), C.byref(y), C.byref(child))
        if not ok:
            raise RuntimeError('No se encontró la ventana de prueba')
        xtst.XTestFakeMotionEvent(conn, -1, x.value, y.value, 0)
        xtst.XTestFakeButtonEvent(conn, 1, 1, 0)
        xtst.XTestFakeButtonEvent(conn, 1, 0, 70)
        x11.XFlush(conn)
        time.sleep(.35)
    finally:
        x11.XCloseDisplay(conn)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('binary', type=Path)
    ap.add_argument('screenshot', type=Path)
    ap.add_argument('--xvfb', default='Xvfb')
    ap.add_argument('--click', metavar=('X','Y'), type=int, nargs=2)
    args = ap.parse_args()
    read, write = os.pipe()
    server = subprocess.Popen([args.xvfb, '-displayfd', str(write), '-screen', '0', '1120x850x24', '-nolisten', 'tcp'], pass_fds=(write,))
    os.close(write)
    app = None
    try:
        if not select.select([read], [], [], 10)[0]:
            raise RuntimeError('Xvfb no abrió una pantalla en 10 s')
        display = os.read(read, 64).decode().strip()
        if not display.isdecimal():
            raise RuntimeError('Xvfb no devolvió un número de pantalla')
        env = dict(os.environ, DISPLAY=':' + display, LIBGL_ALWAYS_SOFTWARE='1')
        env.pop('WAYLAND_DISPLAY', None)
        app = subprocess.Popen([str(args.binary.resolve())], env=env)
        for _ in range(36):
            status = app.poll()
            if status is not None:
                raise RuntimeError(f'Pliego se cerró antes de mostrar su ventana: {status}')
            candidate = window_id(env['DISPLAY'])
            if candidate:
                time.sleep(.8)
                if args.click:
                    click_in_test_display(env['DISPLAY'], candidate, args.click)
                subprocess.run(['import', '-window', candidate, str(args.screenshot.resolve())], env=env, check=True)
                print(f'Ventana Pliego: {candidate}; captura: {args.screenshot}')
                return
            time.sleep(.25)
        raise RuntimeError('Pliego no mostró una ventana')
    finally:
        os.close(read)
        if app is not None and app.poll() is None:
            app.terminate()
            app.wait(timeout=5)
        if server.poll() is None:
            server.terminate()
            server.wait(timeout=5)


if __name__ == '__main__':
    main()
