import { PauseIcon, PlayIcon, RewindIcon, FastForwardIcon, Volume2Icon, Volume1Icon, VolumeOffIcon } from "lucide-react";
import { Tooltip, TooltipContent, TooltipTrigger } from "../ui/tooltip";
import { useMemo } from "react";
import { Button } from "../ui/button";
import { Slider } from "../ui/slider";
import { formatTime } from "@/helpers/time";
import { useVideo, VOLUME_DEFAULT } from "@/context/video";

export function VideoPlayer() {
    const {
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
    } = useVideo();

    const volumeIconByVolume = useMemo(() => {
        if (volume === 0) return <VolumeOffIcon size={16} />
        if (volume < 50) return <Volume1Icon size={16} />
        return <Volume2Icon size={16} />
    }, [volume])

    if (!videoAssetSrc) return null

    return (
        <div className="relative min-h-64 bg-black rounded-md block w-full aspect-video object-cover group">
            <video
                src={videoAssetSrc}
                className="w-full h-full object-cover"
                ref={videoRef}
                onClick={handleTogglePlayPause}
                onPlay={handlePlay}
                onPause={handlePause}
                onTimeUpdate={handleTimeUpdate}
                onLoadedMetadata={handleLoadedMetadata}
                onContextMenu={(event) => event.preventDefault()}
            />
            <div className="absolute bottom-0 left-0 right-0 bg-black/50 text-white text-sm opacity-0 group-hover:opacity-100 transition-opacity duration-300">
                <div>
                    <Slider value={[progress]} onValueChange={handleTimeChange} max={duration || 1} min={0} step={1} orientation="horizontal" />
                </div>
                <div className="flex items-center justify-between px-4 pt-2">
                    <div>
                        <p>{formatTime(progress ?? 0)} / {formatTime(duration ?? 0)}</p>
                    </div>
                    <div className="flex items-center justify-center gap-2">
                        <Tooltip>
                            <TooltipTrigger
                                render={
                                    <Button
                                        variant="ghost"
                                        size="icon"
                                        onClick={handleSkipBackward}
                                        aria-label="Voltar 10 segundos"
                                    />
                                }
                            >
                                <RewindIcon size={16} />
                            </TooltipTrigger>
                            <TooltipContent>
                                <p>Voltar 10 segundos</p>
                            </TooltipContent>
                        </Tooltip>
                        <Tooltip>
                            <TooltipTrigger
                                render={
                                    <Button
                                        variant="ghost"
                                        size="icon"
                                        onClick={playing ? handlePause : handlePlay}
                                        aria-label={playing ? "Pausar vídeo" : "Reproduzir vídeo"}
                                    />
                                }
                            >
                                {playing ? <PauseIcon size={16} /> : <PlayIcon size={16} />}
                            </TooltipTrigger>
                            <TooltipContent>
                                <p>{playing ? "Pausar vídeo" : "Reproduzir vídeo"}</p>
                            </TooltipContent>
                        </Tooltip>
                        <Tooltip>
                            <TooltipTrigger
                                render={
                                    <Button
                                        variant="ghost"
                                        size="icon"
                                        onClick={handleSkipForward}
                                        aria-label="Avançar 10 segundos"
                                    />
                                }
                            >
                                <FastForwardIcon size={16} />
                            </TooltipTrigger>
                            <TooltipContent>
                                <p>Avançar 10 segundos</p>
                            </TooltipContent>
                        </Tooltip>
                        <Tooltip>
                            <TooltipTrigger
                                render={<div className="flex items-center gap-2 w-24" />}
                            >
                                <button
                                    type="button"
                                    className="inline-flex items-center justify-center"
                                    onClick={volume === 0 ? handleUnmuteVolume : handleMuteVolume}
                                    aria-label={volume === 0 ? "Ativar som" : "Silenciar"}
                                >
                                    {volumeIconByVolume}
                                </button>
                                <Slider
                                    defaultValue={[VOLUME_DEFAULT]}
                                    max={100}
                                    min={0}
                                    step={1}
                                    value={[volume]}
                                    onValueChange={handleVolumeChange}
                                    orientation="horizontal"
                                    className="mx-auto w-full max-w-xs"
                                />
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
