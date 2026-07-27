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
