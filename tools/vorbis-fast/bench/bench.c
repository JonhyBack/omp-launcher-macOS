#include <windows.h>
#include <stdio.h>
#include <string.h>
typedef struct { size_t(*r)(void*,size_t,size_t,void*); int(*s)(void*,long long,int); int(*c)(void*); long(*t)(void*);} CB;
typedef struct { char opaque[1024]; } OVF;
typedef int (*OPEN)(void*,OVF*,char*,long,CB);
typedef long (*READ)(OVF*,char*,int,int,int,int,int*);
typedef int (*CLEAR)(OVF*);
static unsigned char*buf; static long len,pos;
static int dbg; static size_t rd(void*p,size_t sz,size_t n,void*d){if(dbg&&dbg++<20)fprintf(stderr,"rd %u %u pos %ld\n",(unsigned)sz,(unsigned)n,pos);size_t k=sz*n; if(k>(size_t)(len-pos))k=len-pos; memcpy(p,buf+pos,k);pos+=k;return sz?k/sz:0;}
static int sk(void*d,long long o,int w){if(dbg&&dbg++<20)fprintf(stderr,"sk %lld %d\n",o,w);long long np=w==0?o:w==1?pos+o:len+o; if(np<0||np>len)return -1;pos=(long)np;return 0;}
static int sk32(void*d,long o,int w){return sk(d,o,w);}
static int cl(void*d){return 0;} static long tl(void*d){return pos;}
int main(int argc,char**argv){
 if(argc<3)return 2; if(getenv("BDBG"))dbg=1;
 FILE*f=fopen(argv[2],"rb");fseek(f,0,SEEK_END);len=ftell(f);fseek(f,0,SEEK_SET);buf=malloc(len);fread(buf,1,len,f);fclose(f);
 HMODULE h=LoadLibraryExA(argv[1],NULL,8); if(!h){printf("load fail %lu\n",GetLastError());return 1;}
 OPEN o=(OPEN)GetProcAddress(h,"ov_open_callbacks");READ r=(READ)GetProcAddress(h,"ov_read");CLEAR c=(CLEAR)GetProcAddress(h,"ov_clear");
 if(!o||!r||!c){printf("missing exports\n");return 1;}
 LARGE_INTEGER fq,a,b;QueryPerformanceFrequency(&fq);
 static char pcm[4096];
 for(int it=0;it<3;it++){
  OVF vf;memset(&vf,0,sizeof vf);pos=0;CB cb={rd,sk,cl,tl};  /* 2003 vorbisfile: 32-bit offset */
  long long tot=0;QueryPerformanceCounter(&a);
  int e=o(buf,&vf,NULL,0,cb); if(e){printf("open err %d\n",e);return 1;}
  int bs;long n;while((n=r(&vf,pcm,4096,0,2,1,&bs))>0)tot+=n;
  c(&vf);QueryPerformanceCounter(&b);
  double s=(double)(b.QuadPart-a.QuadPart)/fq.QuadPart;
  printf("%s iter%d pcm=%lld sec=%.4f ms/786432=%.2f xRT=%.1f\n",argv[1],it,tot,s,s*1000*786432.0/tot,(tot/176400.0)/s);fflush(stdout);
 }
 return 0;}
