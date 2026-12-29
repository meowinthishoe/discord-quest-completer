import { EXECUTABLE_OS } from '@/constants/constants';

const ILLEGAL_CHARS = ['>', '<', ':', '"', '|', '?', '*'];

export function isValidPath(name: string) {
    return !ILLEGAL_CHARS.some(char => name.includes(char));
}

/**
 * Turns a pasted executable path into the relative form used by Discord's game list,
 * e.g. `"C:\Games\Foo\foo.exe"` becomes `Games/Foo/foo.exe`.
 *
 * Throws an `Error` with a user-facing message if the path can't be used.
 */
export function normalizeExecutablePath(input: string, os: string): string {
    const segments = input
        .trim()
        .replace(/^["'`]+|["'`]+$/g, '')
        .replace(/^[a-z]:/i, '')
        .split(/[\\/]+/)
        .map(segment => segment.trim())
        .filter(segment => segment !== '' && segment !== '.');

    if (segments.length === 0) {
        throw new Error('Enter an executable path, for example Game Folder/game.exe');
    }
    if (segments.includes('..')) {
        throw new Error('The path can\'t contain ".."');
    }

    const name = segments.join('/');
    if (!isValidPath(name)) {
        throw new Error(`The path can't contain any of ${ILLEGAL_CHARS.join(' ')}`);
    }
    if (os === EXECUTABLE_OS.WINDOWS && !/[^/]\.exe$/i.test(name)) {
        throw new Error('The path must end with an .exe file');
    }
    return name;
}
