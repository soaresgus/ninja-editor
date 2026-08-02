import { convertFileSrc } from "@tauri-apps/api/core";

export function getFileExtension(filename: string) {
    return filename.split(".").pop()?.toLowerCase() ?? "";
}

export function getFileSize(size: number) {
    const units = ["B", "KB", "MB", "GB", "TB"];
    const index = Math.floor(Math.log(size) / Math.log(1024));
    return (size / Math.pow(1024, index)).toFixed(2) + " " + units[index];
}

export function getFileName(filename: string) {
    return filename.split("/").pop() ?? "";
}

export type VideoFrameCapture = {
    time: number;
    dataUrl: string;
};

const DEFAULT_FRAME_COUNT = 5;
const LOAD_TIMEOUT_MS = 30_000;
const SEEK_TIMEOUT_MS = 10_000;

function withTimeout<T>(promise: Promise<T>, ms: number, message: string): Promise<T> {
    return new Promise((resolve, reject) => {
        const timer = window.setTimeout(() => reject(new Error(message)), ms);
        promise.then(
            (value) => {
                window.clearTimeout(timer);
                resolve(value);
            },
            (error) => {
                window.clearTimeout(timer);
                reject(error);
            },
        );
    });
}

async function createSameOriginVideoUrl(videoPath: string): Promise<string> {
    // convertFileSrc is cross-origin for canvas → toDataURL throws SecurityError.
    // Fetching into a blob URL makes the video same-origin so frame export works.
    const assetUrl = convertFileSrc(videoPath);
    const response = await fetch(assetUrl);
    if (!response.ok) {
        throw new Error(`Failed to fetch video (${response.status})`);
    }
    const blob = await response.blob();
    return URL.createObjectURL(blob);
}

function loadVideo(src: string): Promise<HTMLVideoElement> {
    return new Promise((resolve, reject) => {
        const video = document.createElement("video");
        video.preload = "auto";
        video.muted = true;
        video.playsInline = true;
        video.style.cssText =
            "position:fixed;left:-99999px;top:0;width:1px;height:1px;opacity:0;pointer-events:none;";

        const onLoaded = () => {
            cleanup();
            resolve(video);
        };
        const onError = () => {
            cleanup();
            reject(new Error("Failed to load video"));
        };
        const cleanup = () => {
            video.removeEventListener("loadeddata", onLoaded);
            video.removeEventListener("error", onError);
        };

        video.addEventListener("loadeddata", onLoaded);
        video.addEventListener("error", onError);
        document.body.appendChild(video);
        video.src = src;
    });
}

function seekVideo(video: HTMLVideoElement, time: number): Promise<void> {
    return new Promise((resolve, reject) => {
        if (Math.abs(video.currentTime - time) < 0.001) {
            resolve();
            return;
        }

        const onSeeked = () => {
            cleanup();
            resolve();
        };
        const onError = () => {
            cleanup();
            reject(new Error("Failed to seek video"));
        };
        const cleanup = () => {
            video.removeEventListener("seeked", onSeeked);
            video.removeEventListener("error", onError);
        };

        video.addEventListener("seeked", onSeeked);
        video.addEventListener("error", onError);
        video.currentTime = time;
    });
}

function waitForFrame(): Promise<void> {
    return new Promise((resolve) => {
        requestAnimationFrame(() => {
            requestAnimationFrame(() => resolve());
        });
    });
}

/**
 * Captures evenly spaced frames across the video duration.
 * Always includes the first (t=0) and last (t=duration) frames;
 * intermediates are at i * duration / (count - 1).
 */
export async function getVideoFrames(
    videoPath: string,
    frameCount = DEFAULT_FRAME_COUNT,
): Promise<VideoFrameCapture[]> {
    if (frameCount < 2) {
        throw new Error("frameCount must be at least 2");
    }

    const objectUrl = await createSameOriginVideoUrl(videoPath);
    const video = await withTimeout(
        loadVideo(objectUrl),
        LOAD_TIMEOUT_MS,
        "Timed out loading video for frame capture",
    );
    const duration = video.duration;

    if (!Number.isFinite(duration) || duration <= 0) {
        URL.revokeObjectURL(objectUrl);
        video.remove();
        throw new Error("Invalid video duration");
    }

    const canvas = document.createElement("canvas");
    const ctx = canvas.getContext("2d");
    if (!ctx) {
        URL.revokeObjectURL(objectUrl);
        video.remove();
        throw new Error("Canvas not supported");
    }

    const frames: VideoFrameCapture[] = [];

    try {
        for (let i = 0; i < frameCount; i++) {
            const time = (duration * i) / (frameCount - 1);
            const seekTo = i === frameCount - 1 ? Math.max(0, duration - 0.05) : time;

            await withTimeout(
                seekVideo(video, seekTo),
                SEEK_TIMEOUT_MS,
                `Timed out seeking to ${seekTo.toFixed(2)}s`,
            );
            await waitForFrame();

            const width = video.videoWidth || 1;
            const height = video.videoHeight || 1;
            canvas.width = width;
            canvas.height = height;
            ctx.drawImage(video, 0, 0, width, height);

            frames.push({
                time,
                dataUrl: canvas.toDataURL("image/jpeg", 0.85),
            });
        }
    } finally {
        video.removeAttribute("src");
        video.load();
        video.remove();
        URL.revokeObjectURL(objectUrl);
    }

    return frames;
}
