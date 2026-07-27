import { PlusCircleIcon } from "lucide-react";
import { FileSelectorProps } from "./types";
import { useCallback } from "react";
import { open } from "@tauri-apps/plugin-dialog";

export function FileSelector({ onChange }: FileSelectorProps) {
    const handleSelectFile = useCallback(() => {
        void (async () => {
            const selected = await open({
                multiple: false,
                filters: [
                    {
                        name: "Video",
                        extensions: ["mp4", "mov", "mkv", "webm", "avi", "m4v"],
                    },
                ],
            });

            if (typeof selected === "string") {
                onChange(selected);
            }
        })();
    }, [onChange]);

    return (
        <div className="min-h-64 max-w-2xl flex flex-col items-center justify-center gap-2 group hover:border-zinc-300 rounded-md border-2 border-dashed border-zinc-400">
            <button type="button" className="w-full h-full flex flex-col items-center justify-center gap-2 cursor-pointer transition-colors" onClick={handleSelectFile}>
                <PlusCircleIcon size={48} className="text-zinc-400 transition-colors group-hover:text-zinc-300 " />
                <span className="text-zinc-400 transition-colors group-hover:text-zinc-300 font-medium">Selecione um arquivo de vídeo</span>
            </button>
        </div>
    );
}
