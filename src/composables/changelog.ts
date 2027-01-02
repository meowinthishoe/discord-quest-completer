import { getVersion } from '@tauri-apps/api/app';
import { ref } from 'vue';
import changelog from '../../CHANGELOG.md?raw';

interface ChangelogEntry {
    version: string;
    changes: string[];
}

const SEEN_VERSION_KEY = 'seen-version';

const entries: ChangelogEntry[] = changelog.split(/^## /m).slice(1).map(section => {
    const [version, ...lines] = section.split(/\r?\n/);
    return {
        version: version.trim(),
        changes: lines.filter(line => line.startsWith('- ')).map(line => line.slice(2)),
    };
});

function isNewer(version: string, other: string) {
    return version.localeCompare(other, 'en', { numeric: true }) > 0;
}

/**
 * Finds what changed since the version that was used before.
 * Must be called before the settings are loaded, because that saves their defaults.
 */
export function useChangelog() {
    const seenVersion = localStorage.getItem(SEEN_VERSION_KEY);
    // Versions before 27.1.3 didn't save which one was used, but they did save settings
    const isNewInstall = seenVersion === null && localStorage.getItem('folder-mode') === null;

    const news = ref<ChangelogEntry[]>([]);
    let currentVersion = '';

    function markAsSeen() {
        localStorage.setItem(SEEN_VERSION_KEY, currentVersion);
        news.value = [];
    }

    async function load() {
        currentVersion = await getVersion();
        if (!isNewInstall) {
            news.value = entries.filter(({ version }) => seenVersion === null
                ? version === currentVersion
                : isNewer(version, seenVersion) && !isNewer(version, currentVersion));
        }
        if (news.value.length === 0) {
            markAsSeen();
        }
    }
    load().catch(error => console.error('Failed to load the changelog:', error));

    return { news, markAsSeen };
}
