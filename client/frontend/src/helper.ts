import { Dictionary, Schedule } from "./schema";

export function formatShortDate(d : Date) : string {
    if(!d) return "";
    let date = new Date(d);
    return `${date.getFullYear()}-${(date.getMonth()+1).toString().padStart(2, '0')}-${(date.getDate()).toString().padStart(2, '0')}`
}

export function formatShortTime(d : Date) : string {
    if(!d) return "";
    let date = new Date(d);
    return `${date.getHours()}:${(date.getMinutes()).toString().padStart(2, '0')}`
}

export function formatShortDateTime(d : Date) : string {
    if(!d) return "";
    return `${formatShortDate(d)} ${formatShortTime(d)}`;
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

// Truncate the date by setting the time components to zero
function truncateDate(date: Date): Date {
    date.setHours(0, 0, 0, 0);
    return date;
}

export function calcThisWeekStartDate(delta?: number): Date {
    const today = truncateDate(new Date());
    const currentDay = today.getDay();
    const monday = new Date(today);
    monday.setDate(today.getDate() - currentDay + 1);
    if (delta) {
        monday.setDate(monday.getDate() + delta);
    }
    return monday;
}
  
export function calcThisWeekEndDate(delta?: number): Date {
    const today = truncateDate(new Date());
    const currentDay = today.getDay();
    const sunday = new Date(today);
    sunday.setDate(today.getDate() - currentDay + 7);
    if (delta) {
        sunday.setDate(sunday.getDate() + delta);
    }
    return sunday;
}
  
export function* dateIterator(startDate: Date, endDate: Date): Generator<Date, void, undefined> {
    let currentDate = new Date(startDate);
    while (currentDate <= endDate) {
      yield new Date(currentDate);
      currentDate.setDate(currentDate.getDate() + 1);
    }
}

export function getShiftForWorker(workerId: number, date: string, schedules: Schedule[]) : string {
    let shift = schedules.find(s => s.workerId === workerId && date === s.shiftId.substring(0,10));
    if(shift) {
        return `Shift # ${shift.shiftId.substring(11,13)}`;
    }
    return '';
}

export function startOfWeek(date: any): Date {
    date = new Date(date);
    var diff = date.getDate() - date.getDay() + (date.getDay() === 0 ? -6 : 1);
    return new Date(date.setDate(diff));
  } 
  