use voz_pokka::*;use std::time::Instant;
fn main(){let a:Vec<String>=std::env::args().collect();let h=Habla::abrir(&a[1]).unwrap();
match a[2].as_str(){"afinar"=>{let v=voz_pokka::voz("es").unwrap();println!("{:?}",h.afinar("es",&v));}
"nucleos"=>{let v=voz_pokka::voz("es").unwrap();for n in 1..=pokka_core::pool::possible(){nucleos(n);println!("{n} nucleos: {:.1} veces mas deprisa que el habla",h.medir("es",&v).unwrap());}println!("afinado: {:?}",h.afinar("es",&v));}
"copiar"=>{let x:Vec<f32>=std::fs::read(&a[3]).unwrap().chunks_exact(4).map(|b|f32::from_le_bytes(b.try_into().unwrap())).collect();let t=Instant::now();let v=h.copiar(&x).unwrap();println!("voz {} numeros en {:.1}s",v.len(),t.elapsed().as_secs_f32());di(&h,&v,&a[4],&a[5]);}
v=>{let v=voz_pokka::voz(v).unwrap();di(&h,&v,&a[3],&a[4]);}}}
fn di(h:&Habla,v:&[f32],t:&str,sal:&str){let i=Instant::now();let mut x=vec![];let mut p=0.;let mut w=vec![];
h.decir(t,"es",v,|a,b|{if x.is_empty()&& !a.is_empty(){p=i.elapsed().as_secs_f32()*1000.;}x.extend_from_slice(a);w.extend(b);true}).unwrap();let s=x.len() as f32/24000.;
println!("{:.1}s de audio; la primera palabra a los {:.0}ms {:.1}x",s,p,s/i.elapsed().as_secs_f32());println!("{}",w.iter().map(|w|format!("{}@{:.2}",&t[w.ini..w.fin],w.muestra as f32/24000.)).collect::<Vec<_>>().join(" "));
std::fs::write(sal,x.iter().flat_map(|x|x.to_le_bytes()).collect::<Vec<u8>>()).unwrap();}
