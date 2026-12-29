import { createGlobalState, useIntervalFn } from '@vueuse/core';
import { invoke } from '@tauri-apps/api/core';
import { ref } from 'vue';
import { useGlobalState } from './app-state';

const MINUTE = 60_000;
/** Quests usually take 15 minutes. The extra one gives Discord time to notice the game. */
const QUEST_TIME = 16 * MINUTE;
/** Timers slow down to one tick a minute while minimized, so a longer gap means the PC slept. */
const LONGEST_TICK = 2 * MINUTE;

interface QuestTimer {
    key: string;
    gameName: string;
    elapsed: number;
    isDone: boolean;
    /** Arguments that identify the process, unset when it can't tell whether the game is open. */
    process?: Record<string, unknown>;
    onClosed: () => void;
}

export interface QuestMessage {
    key: string;
    text: string;
    isDone: boolean;
}

function playSound() {
    const audio = new AudioContext();
    [660, 880].forEach((frequency, i) => {
        const start = audio.currentTime + i * 0.25;
        const tone = audio.createOscillator();
        const volume = audio.createGain();
        tone.frequency.value = frequency;
        volume.gain.setValueAtTime(0.2, start);
        volume.gain.exponentialRampToValueAtTime(0.001, start + 0.4);
        tone.connect(volume).connect(audio.destination);
        tone.start(start);
        tone.stop(start + 0.4);
    });
    setTimeout(() => audio.close(), 2000);
}

/** Tells the user when a game has been running long enough for its quest. */
export const useQuestTimer = createGlobalState(() => {
    const { addLog } = useGlobalState();
    const timers = ref<QuestTimer[]>([]);
    const messages = ref<QuestMessage[]>([]);
    let lastTick = 0;

    const { pause, resume } = useIntervalFn(tick, 1000, { immediate: false });

    function dismiss(key: string) {
        messages.value = messages.value.filter(message => message.key !== key);
    }

    function start(timer: Pick<QuestTimer, 'key' | 'gameName' | 'process' | 'onClosed'>) {
        stop(timer.key);
        if (timers.value.length === 0) {
            lastTick = Date.now();
            resume();
        }
        timers.value.push({ ...timer, elapsed: 0, isDone: false });
    }

    function stop(key: string) {
        dismiss(key);
        timers.value = timers.value.filter(timer => timer.key !== key);
        if (timers.value.length === 0) {
            pause();
        }
    }

    function notify(key: string, text: string, isDone: boolean) {
        dismiss(key);
        messages.value.push({ key, text, isDone });
        addLog(isDone ? 'info' : 'warning', text);
        invoke('request_attention').catch(console.error);
        try {
            playSound();
        } catch (error) {
            console.error('Failed to play the sound:', error);
        }
    }

    function tick() {
        const now = Date.now();
        const passed = now - lastTick;
        lastTick = now;
        for (const timer of timers.value) {
            void update(timer, passed > 0 && passed <= LONGEST_TICK ? passed : 0);
        }
    }

    async function update(timer: QuestTimer, passed: number) {
        if (timer.process) {
            const isRunning = await invoke<boolean>('is_game_running', timer.process).catch(() => true);
            // Stopped in the meantime
            if (!timers.value.includes(timer)) {
                return;
            }
            if (!isRunning) {
                const minutes = Math.floor(timer.elapsed / MINUTE);
                stop(timer.key);
                timer.onClosed();
                if (!timer.isDone) {
                    notify(timer.key, `${timer.gameName} was closed after ${minutes} min, so its quest may not be done. Press Play to run it again.`, false);
                }
                return;
            }
        }

        timer.elapsed += passed;
        if (!timer.isDone && timer.elapsed >= QUEST_TIME) {
            timer.isDone = true;
            notify(timer.key, `15 minutes are up! Your ${timer.gameName} quest should be done. Check Discord and claim your reward.`, true);
        }
    }

    /** Time left as minutes and seconds, or an empty string when the game has no timer. */
    function timeLeft(key: string) {
        const timer = timers.value.find(timer => timer.key === key);
        if (!timer) {
            return '';
        }
        const seconds = Math.max(0, Math.ceil((QUEST_TIME - timer.elapsed) / 1000));
        return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;
    }

    return { messages, start, stop, dismiss, timeLeft };
});
