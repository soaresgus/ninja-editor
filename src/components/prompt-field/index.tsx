import { AstroidIcon, Loader2Icon, SendIcon } from "lucide-react";
import { Label } from "../ui/label";
import { Textarea } from "../ui/textarea";
import { PromptFieldProps } from "./types";
import { Button } from "../ui/button";

export function PromptField({ value, onChange, onSend, disabled, isLoading }: PromptFieldProps) {
    return (
        <div className="flex flex-col gap-2">
            <Label htmlFor="prompt">
                <AstroidIcon size={24} />
                Digite o que deseja que a I.A realize no vídeo
            </Label>
            <div className="relative h-full w-full">
                <Textarea
                    id="prompt"
                    value={value}
                    draggable={false}
                    onChange={(e) => onChange(e.target.value)}
                    placeholder='Ex.: Corte os primeiros 10 segundos do video'
                    className="w-full h-full bg-transparent border-none outline-none resize-none"
                />
                <Button type="button" variant="default" onClick={onSend} disabled={!value.trim() || disabled || isLoading} className="absolute right-2 bottom-2 w-10 h-10 rounded-full cursor-pointer disabled:cursor-not-allowed">
                    {isLoading ? <Loader2Icon size={24} className="animate-spin" /> : <SendIcon size={24} />}
                    <span className="sr-only">Enviar</span>
                </Button>
            </div>
        </div>
    )
}
