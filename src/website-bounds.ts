export type DockBounds={x:number;y:number;width:number;height:number};
export function physicalBounds(rect:{left:number;top:number;right:number;bottom:number},scale:number):DockBounds{
 const x=Math.ceil(rect.left*scale),y=Math.ceil(rect.top*scale);
 return {x,y,width:Math.floor(rect.right*scale)-x,height:Math.floor(rect.bottom*scale)-y};
}
