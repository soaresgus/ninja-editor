import { PlusCircleIcon, VideoIcon, XIcon } from "lucide-react";
import { FileSelectorProps } from "./types";
import { useCallback } from "react";
import { Attachment, AttachmentMedia, AttachmentContent, AttachmentTitle, AttachmentDescription, AttachmentActions, AttachmentAction } from "../ui/attachment";
import { getFileExtension, getFileName, getFileSize } from "@/helpers/file";

export function FileSelector({ value, onChange }: FileSelectorProps) {
    const handleClick = useCallback(() => {
        const input = document.createElement("input");
        input.type = "file";
        input.onchange = (e) => {
            if (e.currentTarget instanceof HTMLInputElement) {
                onChange(e.currentTarget.value ?? null);
                console.log(e.currentTarget.value);
            }
        };
        input.click();
    }, [onChange, value]);

    const handleRemove = useCallback(() => {
        onChange(null);
    }, [onChange]);

    return (
        <div className="min-h-64 flex flex-col items-center justify-center gap-2 group hover:border-zinc-300 rounded-md border-2 border-dashed border-zinc-400">
            {value ? (
                <Attachment>
                    <AttachmentMedia>
                        <VideoIcon />
                    </AttachmentMedia>
                    <AttachmentContent>
                        <AttachmentTitle>{getFileName(value)}</AttachmentTitle>
                        <AttachmentDescription>{getFileExtension(value)} · {getFileSize(1000)}</AttachmentDescription>
                    </AttachmentContent>
                    <AttachmentActions>
                        <AttachmentAction aria-label="Remove file" onClick={handleRemove}>
                            <XIcon />
                        </AttachmentAction>
                    </AttachmentActions>
                </Attachment>
            ) : (
                <button type="button" className="w-full h-full flex flex-col items-center justify-center gap-2 cursor-pointer transition-colors" onClick={handleClick}>
                    <PlusCircleIcon size={48} className="text-zinc-400 transition-colors group-hover:text-zinc-300 " />
                    <span className="text-zinc-400 transition-colors group-hover:text-zinc-300 font-medium">Selecione um arquivo de vídeo</span>
                </button>
            )}

        </div>
    );
}
