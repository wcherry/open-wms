import { Dictionary } from "./schema";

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

export function formatPhoneNumber(phone : String) : String {
    if(!phone) return "";
    return phone.replace(/(\d{3})(\d{3})(\d{4})/, '$1-$2-$3');
}

export function formatPhoneNumberLive(phoneNumber : string) : string {
    let digits = phoneNumber.replace(/\D/g,'');
    let areaCode = digits.substring(0,3);
    let prefix = digits.substring(3,6);
    let lineNumber = digits.substring(6,10);
    if(digits.length > 6) {
      return `(${areaCode}) ${prefix}-${lineNumber}`;
    } else if(digits.length > 3) {
      return  `(${areaCode}) ${prefix}`;
    } else if(digits.length > 0) {
      return `(${areaCode}`;
    }
    return '';
}

export function getDict(settings: Dictionary<Dictionary<string>> | null, warehouse: string, key : string) : string {
    if(!settings) return '';
    if(settings[warehouse] && settings[warehouse][key]) {
        return settings[warehouse][key];
    } if(settings['0'] && settings['0'][key]) {
        return settings['0'][key];
    }
    return '';
}
