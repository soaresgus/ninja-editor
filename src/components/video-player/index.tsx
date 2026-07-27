import { PauseIcon, PlayIcon, RewindIcon, FastForwardIcon, Volume2Icon, Volume1Icon, VolumeOffIcon } from "lucide-react";
import { Tooltip, TooltipContent, TooltipTrigger } from "../ui/tooltip";
import { convertFileSrc } from "@tauri-apps/api/core";
import { useState, useRef, useCallback, useMemo } from "react";
import { VideoPlayerProps } from "./types";
import { Button } from "../ui/button";
import { Slider } from "../ui/slider";
import { formatTime } from "@/helpers/time";

const VOLUME_DEFAULT = 50

export function VideoPlayer({ videoSrc: videoSrcProp }: VideoPlayerProps) {
    const [playing, setPlaying] = useState(false)
    const [volume, setVolume] = useState(VOLUME_DEFAULT)
    const [progress, setProgress] = useState(0)

    const videoRef = useRef<HTMLVideoElement>(null)

    const handlePlay = useCallback(() => {
        setPlaying(true)
        videoRef.current?.play()
    }, [videoRef])

    const handlePause = useCallback(() => {
        setPlaying(false)
        videoRef.current?.pause()
    }, [videoRef])

    const handleTogglePlayPause = useCallback(() => {
        if (playing) {
            return handlePause()
        }

        return handlePlay()
    }, [playing, handlePause, handlePlay])

    const handleSkipForward = useCallback(() => {
        if (videoRef.current) {
            videoRef.current.currentTime += 10
        }
    }, [videoRef])

    const handleSkipBackward = useCallback(() => {
        if (videoRef.current) {
            videoRef.current.currentTime -= 10
        }
    }, [videoRef])

    const handleVolumeChange = useCallback((value: number | readonly number[]) => {
        const next = Array.isArray(value) ? value[0] : value
        if (next == null || !videoRef.current) return
        videoRef.current.volume = next / 100
        setVolume(next)
    }, [])

    const handleTimeChange = useCallback((value: number | readonly number[]) => {
        const next = Array.isArray(value) ? value[0] : value
        if (next == null || !videoRef.current) return
        videoRef.current.currentTime = next
        setProgress(next)
    }, [])

    const handleTimeUpdate = useCallback(() => {
        if (videoRef.current) {
            setProgress(videoRef.current.currentTime)
        }
    }, [videoRef])

    const handleMuteVolume = useCallback(() => {
        if (videoRef.current) {
            videoRef.current.volume = 0
            setVolume(0)
        }
    }, [videoRef])

    const handleUnmuteVolume = useCallback(() => {
        if (videoRef.current) {
            videoRef.current.volume = VOLUME_DEFAULT / 100
            setVolume(VOLUME_DEFAULT)
        }
    }, [videoRef])

    const videoSrc = useMemo(
        () => (videoSrcProp ? convertFileSrc(videoSrcProp) : null),
        [videoSrcProp],
    );

    const volumeIconByVolume = useMemo(() => {
        if (volume === 0) return <VolumeOffIcon size={16} />
        if (volume < 50) return <Volume1Icon size={16} />
        return <Volume2Icon size={16} />
    }, [volume])

    if (!videoSrc) return null

    return (
        <div className="relative min-h-64 bg-black rounded-md block w-full aspect-video object-cover group">
            <video src={videoSrc} className="w-full h-full object-cover" ref={videoRef} onClick={handleTogglePlayPause} onPlay={handlePlay} onPause={handlePause} onTimeUpdate={handleTimeUpdate} onContextMenu={(event) => event.preventDefault()} />
            <div className="absolute bottom-0 left-0 right-0 bg-black/50 text-white text-sm opacity-0 group-hover:opacity-100 transition-opacity duration-300">
                <div>
                    <Slider value={[progress]} onValueChange={handleTimeChange} max={videoRef.current?.duration ?? 0} min={0} step={1} orientation="horizontal" />
                </div>
                <div className="flex items-center justify-between px-4 pt-2">
                    <div>
                        <p>{formatTime(progress ?? 0)} / {formatTime(videoRef.current?.duration ?? 0)}</p>
                    </div>
                    <div className="flex items-center justify-center gap-2">
                        <Tooltip>
                            <TooltipTrigger>
                                <Button variant="ghost" size="icon" onClick={handleSkipBackward} aria-label="Voltar 10 segundos">
                                    <RewindIcon size={16} />
                                </Button>
                            </TooltipTrigger>
                            <TooltipContent>
                                <p>Voltar 10 segundos</p>
                            </TooltipContent>
                        </Tooltip>
                        <Tooltip>
                            <TooltipTrigger>
                                <Button variant="ghost" size="icon" onClick={playing ? handlePause : handlePlay} aria-label={playing ? "Pausar vídeo" : "Reproduzir vídeo"}>
                                    {playing ? <PauseIcon size={16} /> : <PlayIcon size={16} />}
                                </Button>
                            </TooltipTrigger>
                            <TooltipContent>
                                <p>{playing ? "Pausar vídeo" : "Reproduzir vídeo"}</p>
                            </TooltipContent>
                        </Tooltip>
                        <Tooltip>
                            <TooltipTrigger>
                                <Button variant="ghost" size="icon" onClick={handleSkipForward} aria-label="Avançar 10 segundos">
                                    <FastForwardIcon size={16} />
                                </Button>
                            </TooltipTrigger>
                            <TooltipContent>
                                <p>Avançar 10 segundos</p>
                            </TooltipContent>
                        </Tooltip>
                        <Tooltip>
                            <TooltipTrigger>
                                <div className="flex items-center gap-2 w-24">
                                    <div onClick={volume === 0 ? handleUnmuteVolume : handleMuteVolume}>
                                        {volumeIconByVolume}
                                    </div>
                                    <Slider defaultValue={[VOLUME_DEFAULT]} max={100} min={0} step={1} value={[volume]} onValueChange={handleVolumeChange} orientation="horizontal" className="mx-auto w-full max-w-xs" />
                                </div>
                            </TooltipTrigger>
                            <TooltipContent>
                                <p>Volume {volume}%</p>
                            </TooltipContent>
                        </Tooltip>
                    </div>
                </div>
            </div>
        </div>
    )
}
