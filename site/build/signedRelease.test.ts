import { describe, expect, test } from 'bun:test';
import {
    FIRST_SIGNED_RELEASE,
    MACOS_BUILDS_SIGNED,
    RELEASE_VERSION,
    isSignedRelease,
} from '../src/site-config';

describe('isSignedRelease', () => {
    test('no release is signed while none is named', () => {
        expect(isSignedRelease('99.0.0', null)).toBe(false);
    });

    test.each([
        ['0.31.0', '0.31.0', true],
        ['0.31.1', '0.31.0', true],
        ['0.30.9', '0.31.0', false],
        ['1.0.0', '0.31.5', true],
        ['0.99.99', '1.0.0', false],
        // Text order gets these two wrong.
        ['0.100.0', '0.31.0', true],
        ['0.31.9', '0.31.10', false],
    ])('%s with %s first is %p', (version, first, signed) => {
        expect(isSignedRelease(version, first)).toBe(signed);
    });

    test.each(['v0.31.0', '0.31', '0.31.0-rc.1', ''])('%p is rejected', version => {
        expect(() => isSignedRelease(version, '0.31.0')).toThrow('not an x.y.z version');
        expect(() => isSignedRelease('0.31.0', version)).toThrow('not an x.y.z version');
    });

    test('the site copy follows the two constants', () => {
        expect(MACOS_BUILDS_SIGNED).toBe(isSignedRelease(RELEASE_VERSION, FIRST_SIGNED_RELEASE));
    });
});
