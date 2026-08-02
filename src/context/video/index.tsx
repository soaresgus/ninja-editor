import { convertFileSrc } from "@tauri-apps/api/core";
import {
    createContext,
    useCallback,
    useContext,
    useEffect,
    useMemo,
    useRef,
    useState,
    type RefObject,
} from "react";

export const VOLUME_DEFAULT = 50;

interface VideoContextType {
    sourceVideo: string | null;
    setSourceVideo: (path: string | null) => void;
    videoAssetSrc: string | null;
    playing: boolean;
    volume: number;
    progress: number;
    duration: number;
    videoRef: RefObject<HTMLVideoElement | null>;
    handlePlay: () => void;
    handlePause: () => void;
    handleTogglePlayPause: () => void;
    handleSkipForward: () => void;
    handleSkipBackward: () => void;
    handleVolumeChange: (value: number | readonly number[]) => void;
    handleMuteVolume: () => void;
    handleUnmuteVolume: () => void;
    handleTimeChange: (value: number | readonly number[]) => void;
    handleTimeUpdate: () => void;
    handleLoadedMetadata: () => void;
}

const noop = () => {};
const noopVolume = (_value: number | readonly number[]) => {};

const VideoContext = createContext<VideoContextType>({
    sourceVideo: null,
    setSourceVideo: noop,
    videoAssetSrc: null,
    playing: false,
    volume: VOLUME_DEFAULT,
    progress: 0,
    duration: 0,
    videoRef: { current: null },
    handlePlay: noop,
    handlePause: noop,
    handleTogglePlayPause: noop,
    handleSkipForward: noop,
    handleSkipBackward: noop,
    handleVolumeChange: noopVolume,
    handleMuteVolume: noop,
    handleUnmuteVolume: noop,
    handleTimeChange: noopVolume,
    handleTimeUpdate: noop,
    handleLoadedMetadata: noop,
});

export function VideoProvider({ children }: { children: React.ReactNode }) {
    const [sourceVideo, setSourceVideoState] = useState<string | null>(null);
    const [playing, setPlaying] = useState(false);
    const [volume, setVolume] = useState(VOLUME_DEFAULT);
    const [progress, setProgress] = useState(0);
    const [duration, setDuration] = useState(0);

    const videoRef = useRef<HTMLVideoElement | null>(null);

    const setSourceVideo = useCallback((path: string | null) => {
        videoRef.current?.pause();
        setPlaying(false);
        setProgress(0);
        setDuration(0);
        setSourceVideoState(path);
    }, []);

    const videoAssetSrc = useMemo(
        () => (sourceVideo ? convertFileSrc(sourceVideo) : null),
        [sourceVideo],
    );

    useEffect(() => {
        if (videoRef.current) {
            videoRef.current.volume = volume / 100;
        }
    }, [videoAssetSrc, volume]);

    const handlePlay = useCallback(() => {
        setPlaying(true);
        void videoRef.current?.play();
    }, []);

    const handlePause = useCallback(() => {
        setPlaying(false);
        videoRef.current?.pause();
    }, []);

    const handleTogglePlayPause = useCallback(() => {
        if (playing) {
            handlePause();
            return;
        }
        handlePlay();
    }, [playing, handlePause, handlePlay]);

    const handleSkipForward = useCallback(() => {
        if (videoRef.current) {
            videoRef.current.currentTime += 10;
        }
    }, []);

    const handleSkipBackward = useCallback(() => {
        if (videoRef.current) {
            videoRef.current.currentTime -= 10;
        }
    }, []);

    const handleVolumeChange = useCallback((value: number | readonly number[]) => {
        const next = Array.isArray(value) ? value[0] : value;
        if (next == null || !videoRef.current) return;
        videoRef.current.volume = next / 100;
        setVolume(next);
    }, []);

    const handleTimeChange = useCallback((value: number | readonly number[]) => {
        const next = Array.isArray(value) ? value[0] : value;
        if (next == null || !videoRef.current) return;
        videoRef.current.currentTime = next;
        setProgress(next);
    }, []);

    const handleTimeUpdate = useCallback(() => {
        if (videoRef.current) {
            setProgress(videoRef.current.currentTime);
        }
    }, []);

    const handleLoadedMetadata = useCallback(() => {
        if (videoRef.current) {
            setDuration(videoRef.current.duration || 0);
            videoRef.current.volume = volume / 100;
        }
    }, [volume]);

    const handleMuteVolume = useCallback(() => {
        if (videoRef.current) {
            videoRef.current.volume = 0;
            setVolume(0);
        }
    }, []);

    const handleUnmuteVolume = useCallback(() => {
        if (videoRef.current) {
            videoRef.current.volume = VOLUME_DEFAULT / 100;
            setVolume(VOLUME_DEFAULT);
        }
    }, []);

    return (
        <VideoContext.Provider
            value={{
                sourceVideo,
                setSourceVideo,
                videoAssetSrc,
                playing,
                volume,
                progress,
                duration,
                videoRef,
                handlePlay,
                handlePause,
                handleTogglePlayPause,
                handleSkipForward,
                handleSkipBackward,
                handleVolumeChange,
                handleMuteVolume,
                handleUnmuteVolume,
                handleTimeChange,
                handleTimeUpdate,
                handleLoadedMetadata,
            }}
        >
            {children}
        </VideoContext.Provider>
    );
}

export function useVideo() {
    return useContext(VideoContext);
}
