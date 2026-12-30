export type Folder = {label:string|null;id?:number[]};
type Rule = { id:number[]; threshold:number };
export type Observation = { roots:Rule[]; days:number; idle:number; since:number; expires:number };
export type ObserveAction = {kind:"observe"; roots:Rule[];days:number;idle:number;duration:number} | {kind:"unobserve"};
