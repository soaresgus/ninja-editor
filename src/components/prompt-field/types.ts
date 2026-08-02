export interface PromptFieldProps {
    value: string
    onChange: (value: string) => void
    onSend: () => void
    disabled?: boolean
    isLoading?: boolean
}
