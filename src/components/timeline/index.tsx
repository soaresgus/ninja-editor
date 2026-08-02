import { useVideo } from "@/context/video"
import { getVideoFrames, VideoFrameCapture } from "@/helpers/file";
import { formatTime } from "@/helpers/time"
import { DotIcon, FilePlayIcon, ScissorsIcon, TextIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Button } from "../ui/button";
import { Tooltip, TooltipContent, TooltipTrigger } from "../ui/tooltip";

export function Timeline() {
    const [videoFrames, setVideoFrames] = useState<VideoFrameCapture[]>([]);
    const [framesError, setFramesError] = useState<string | null>(null);
    const [scrubbing, setScrubbing] = useState(false);
    const scrollRef = useRef<HTMLDivElement>(null);
    const trackRef = useRef<HTMLDivElement>(null);
    const { duration, progress, sourceVideo, handleTimeChange } = useVideo()

    useEffect(() => {
        if (!sourceVideo) {
            setVideoFrames([]);
            setFramesError(null);
            return;
        }

        let cancelled = false;
        setFramesError(null);

        getVideoFrames(sourceVideo)
            .then((frames) => {
                if (!cancelled) setVideoFrames(frames);
            })
            .catch((error) => {
                if (!cancelled) {
                    console.error(error);
                    setVideoFrames([]);
                    setFramesError(error instanceof Error ? error.message : String(error));
                }
            });

        return () => {
            cancelled = true;
        };
    }, [sourceVideo]);

    const effectiveDuration = duration || 12 * 60;

    const calculateTimelineItemWidth = () => {
        return (effectiveDuration / 10) * 216;
    };

    const timelineWidth = calculateTimelineItemWidth();
    const playheadLeft =
        effectiveDuration > 0
            ? Math.min(1, Math.max(0, progress / effectiveDuration)) * timelineWidth
            : 0;

    useEffect(() => {
        const scroller = scrollRef.current;
        const track = trackRef.current;
        if (!scroller || !track || timelineWidth <= 0) return;

        const playheadX = track.offsetLeft + playheadLeft;
        const nextScrollLeft = playheadX - scroller.clientWidth / 2;
        const maxScrollLeft = Math.max(0, scroller.scrollWidth - scroller.clientWidth);

        scroller.scrollLeft = Math.min(maxScrollLeft, Math.max(0, nextScrollLeft));
    }, [playheadLeft, timelineWidth]);

    type RulerMark = { time: number; kind: "label" | "dot" };
    const rulerMarks: RulerMark[] = [];
    const endTime = effectiveDuration;
    const majorStep = 10;
    const minorStep = 3;

    for (let t = 0; t <= endTime + 1e-6; t += minorStep) {
        const time = Math.min(t, endTime);
        const isMajor = Math.abs(time % majorStep) < 1e-6 || time === 0;
        const isEnd = Math.abs(time - endTime) < 1e-6;
        if (isMajor || isEnd) {
            rulerMarks.push({ time, kind: "label" });
        } else {
            rulerMarks.push({ time, kind: "dot" });
        }
    }

    const lastMark = rulerMarks[rulerMarks.length - 1];
    if (!lastMark || Math.abs(lastMark.time - endTime) > 1e-6) {
        rulerMarks.push({ time: endTime, kind: "label" });
    } else if (lastMark.kind === "dot") {
        lastMark.kind = "label";
    }

    const seen = new Set<number>();
    const uniqueRulerMarks = rulerMarks.filter((mark) => {
        const key = Math.round(mark.time * 1000);
        if (seen.has(key)) return false;
        seen.add(key);
        return true;
    });

    const seekFromClientX = (clientX: number) => {
        const track = trackRef.current;
        if (!track || duration <= 0 || timelineWidth <= 0) return;

        const x = clientX - track.getBoundingClientRect().left;
        const ratio = Math.min(1, Math.max(0, x / timelineWidth));
        handleTimeChange(ratio * duration);
    };

    const handlePlayheadPointerDown = (event: React.PointerEvent<HTMLDivElement>) => {
        if (duration <= 0) return;

        event.preventDefault();
        event.stopPropagation();
        setScrubbing(true);
        event.currentTarget.setPointerCapture(event.pointerId);
        seekFromClientX(event.clientX);
    };

    const handlePlayheadPointerMove = (event: React.PointerEvent<HTMLDivElement>) => {
        if (!scrubbing) return;
        seekFromClientX(event.clientX);
    };

    const handlePlayheadPointerUp = (event: React.PointerEvent<HTMLDivElement>) => {
        if (!scrubbing) return;
        setScrubbing(false);
        if (event.currentTarget.hasPointerCapture(event.pointerId)) {
            event.currentTarget.releasePointerCapture(event.pointerId);
        }
    };

    return (
        <div ref={scrollRef} className="h-full w-full bg-zinc-600 px-4 py-2 rounded-md overflow-auto">
            <div className="flex-1 flex gap-2 mb-2">
                <Tooltip>
                    <TooltipTrigger render={
                        <Button variant="outline">
                            <ScissorsIcon size={18} className="text-zinc-400" />
                        </Button>
                    }>
                    </TooltipTrigger>
                    <TooltipContent>
                        <p>Corte</p>
                    </TooltipContent>
                </Tooltip>
                <Tooltip>
                    <TooltipTrigger render={
                        <Button variant="outline">
                            <TextIcon size={18} className="text-zinc-400" />
                        </Button>
                    }>
                    </TooltipTrigger>
                    <TooltipContent>
                        <p>Inserir texto</p>
                    </TooltipContent>
                </Tooltip>
                <Tooltip>
                    <TooltipTrigger render={
                        <Button variant="outline">
                            <FilePlayIcon size={18} className="text-zinc-400" />
                        </Button>
                    }>
                    </TooltipTrigger>
                    <TooltipContent>
                        <p>Adicionar vídeo</p>
                    </TooltipContent>
                </Tooltip>
            </div>

            <div
                ref={trackRef}
                className="relative flex flex-col h-full"
                style={{ width: timelineWidth }}
            >
                <div
                    role="slider"
                    aria-label="Posição no vídeo"
                    aria-valuemin={0}
                    aria-valuemax={duration || 0}
                    aria-valuenow={progress}
                    aria-valuetext={formatTime(progress)}
                    tabIndex={duration > 0 ? 0 : -1}
                    className="absolute top-0 z-10 h-full w-0.5 bg-white cursor-ew-resize touch-none"
                    style={{ left: playheadLeft }}
                    onPointerDown={handlePlayheadPointerDown}
                    onPointerMove={handlePlayheadPointerMove}
                    onPointerUp={handlePlayheadPointerUp}
                    onPointerCancel={handlePlayheadPointerUp}
                >
                    <div className="absolute top-0 left-1/2 -translate-x-1/2 flex flex-col items-center w-4 h-full">
                        <div className="w-2.5 h-2.5 bg-white rounded-full shrink-0" />
                    </div>
                </div>

                <div className="relative h-5 w-full shrink-0">
                    {uniqueRulerMarks.map((mark) => {
                        const left =
                            effectiveDuration > 0
                                ? (mark.time / effectiveDuration) * timelineWidth
                                : 0;

                        return (
                            <div
                                key={`${mark.kind}-${mark.time}`}
                                className="absolute top-1/2 -translate-x-1/2 -translate-y-1/2"
                                style={{ left }}
                            >
                                {mark.kind === "label" ? (
                                    <p className="text-xs text-zinc-400 whitespace-nowrap">
                                        {formatTime(mark.time)}
                                    </p>
                                ) : (
                                    <DotIcon size={18} className="text-zinc-400" />
                                )}
                            </div>
                        );
                    })}
                </div>
                <div className="min-h-20">
                    {sourceVideo && (
                        <div
                            className="border-2 border-zinc-800 rounded-md h-20 flex overflow-hidden items-center"
                            style={{ width: calculateTimelineItemWidth() }}
                        >
                            {videoFrames.length > 0 ? (
                                videoFrames.map((frame, index) => (
                                    <img
                                        key={index}
                                        src={frame.dataUrl}
                                        alt={`Frame ${formatTime(frame.time)}`}
                                        className="h-full flex-1 min-w-0 object-cover"
                                    />
                                ))
                            ) : (
                                <p className="px-3 text-xs text-zinc-400">
                                    {framesError ?? "Carregando frames…"}
                                </p>
                            )}
                        </div>
                    )}
                </div>
            </div>
        </div>
    )
}
