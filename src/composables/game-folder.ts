import { createGlobalState, useLocalStorage } from '@vueuse/core';
import { invoke } from '@tauri-apps/api/core';
import { ask, open } from '@tauri-apps/plugin-dialog';
import type { GameExecutable } from '@/types/types';
import { useCustomProgram } from './custom-program';

/**
 * What happens to the game's folder when pressing play:
 * - `create`: a new one is created in the app's `games` folder
 * - `rename`: a folder chosen by the user is renamed
 * - `manual`: nothing, the user is told how to set it up
 */
export type FolderMode = 'create' | 'rename' | 'manual';

interface FolderRename {
    from: string;
    to: string;
    base_folder: string;
    replaces_executable: boolean;
}

export const useGameFolder = createGlobalState(() => {
    const folderMode = useLocalStorage<FolderMode>('folder-mode', 'create');
    const customFolder = useLocalStorage('custom-folder', '');
    const { customProgram } = useCustomProgram();

    async function chooseFolder() {
        const selected = await open({ title: 'Choose a folder to rename', directory: true });
        if (selected) {
            customFolder.value = selected;
        }
    }

    /**
     * Renames the chosen folder to fit the executable, after asking the user.
     * Returns the folder that the executable's path is relative to, or `null` if the user declined.
     */
    async function renameForExecutable(executable: GameExecutable): Promise<string | null> {
        if (!customFolder.value) {
            throw new Error('Choose a folder to rename first');
        }
        const target = {
            folder: customFolder.value,
            path: executable.path,
            executable_name: executable.filename,
        };
        const plan = await invoke<FolderRename>('plan_folder_rename', {
            ...target,
            program_path: customProgram.value || null,
        });

        const needsRename = plan.from !== plan.to;
        // No need to ask about an executable this app has put there itself
        const isOwnExecutable = executable.is_installed && executable.base_folder === plan.base_folder;
        const replaces = plan.replaces_executable && !isOwnExecutable;
        if (needsRename || replaces) {
            const changes = [
                needsRename ? `Rename this folder?\n\nFrom: ${plan.from}\nTo: ${plan.to}` : '',
                replaces ? `${executable.filename} already exists in this folder and will be replaced.` : '',
            ].filter(Boolean).join('\n\n');
            const confirmed = await ask(changes, {
                title: needsRename ? 'Rename folder' : 'Replace file',
                kind: 'warning',
                okLabel: needsRename ? 'Rename' : 'Replace',
                cancelLabel: 'Cancel',
            });
            if (!confirmed) {
                return null;
            }
        }

        await invoke('rename_folder', target);
        customFolder.value = plan.to;
        // The chosen program may be inside the folder that was just renamed
        const rest = customProgram.value.slice(plan.from.length);
        if (customProgram.value.startsWith(plan.from) && /^[\\/]/.test(rest)) {
            customProgram.value = plan.to + rest;
        }
        return plan.base_folder;
    }

    return { folderMode, customFolder, chooseFolder, renameForExecutable };
});
