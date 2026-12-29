import { createGlobalState, useLocalStorage } from '@vueuse/core';
import type { Game, GameExecutable } from '@/types/types';

/** Executable paths added by the user, keyed by game ID and kept between restarts. */
export const useCustomExecutables = createGlobalState(() => {
    const paths = useLocalStorage<Record<string, { name: string; os: string }[]>>('custom-executables', {});

    function getCustomExecutables(gameId: string): GameExecutable[] {
        return (paths.value[gameId] ?? []).map(({ name, os }) => ({
            name,
            os,
            is_launcher: false,
            is_custom: true,
        }));
    }

    function addCustomExecutable(game: Game, name: string, os: string) {
        if (game.executables.some(exe => exe.name.toLowerCase() === name.toLowerCase())) {
            throw new Error('This executable is already in the list');
        }
        paths.value[game.id] = [...(paths.value[game.id] ?? []), { name, os }];
        game.executables.push({ name, os, is_launcher: false, is_custom: true });
    }

    function removeCustomExecutable(game: Game, name: string) {
        const remaining = (paths.value[game.id] ?? []).filter(exe => exe.name !== name);
        if (remaining.length > 0) {
            paths.value[game.id] = remaining;
        } else {
            delete paths.value[game.id];
        }
        game.executables = game.executables.filter(exe => !(exe.is_custom && exe.name === name));
    }

    return { getCustomExecutables, addCustomExecutable, removeCustomExecutable };
});
