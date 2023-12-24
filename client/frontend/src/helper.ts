export function formatShortDate(d : Date) : String {
    if(!d) return "";
    let date = new Date(d);
    return `${date.getFullYear()}-${(date.getMonth()+1).toString().padStart(2, '0')}-${(date.getDate()).toString().padStart(2, '0')}`
}

export function formatShortTime(d : Date) : String {
    if(!d) return "";
    let date = new Date(d);
    return `${date.getHours()}:${(date.getMinutes()).toString().padStart(2, '0')}`
}
