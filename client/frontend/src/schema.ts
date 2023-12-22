export type AuthUser = {
    username: string,
    emailAddress : string,
}

export type Exception = {
    id: number;
    message: string;
    status: string;
    timestamp: Date;
};

export type Warehouse = {
    id: number;
    name: string;
    active: boolean;
};

export type Company = {
    id: number;
    name: string;
    active: boolean;
};

export type User = {
    id?: number;
    name: string;
    active: boolean;
    companies?: string;
};


export type Permission = {
    id: number;
    name: string;
    active: boolean;
};  

export type Role = {
    id: number;
    name: string;
    active: boolean;
  };
    
export interface BaseProps {
    setNotification: (notification: string) => void; 
}