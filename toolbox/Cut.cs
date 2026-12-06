using System; using System.Drawing; using System.Drawing.Imaging; using System.Collections.Generic;
public static class Cut {
  public static string Process(string src, string dst, int thr) {
    Bitmap b = new Bitmap(src); int w=b.Width, h=b.Height;
    Bitmap c = new Bitmap(w,h,PixelFormat.Format32bppArgb);
    using (Graphics g = Graphics.FromImage(c)) g.DrawImage(b,0,0,w,h);
    b.Dispose();
    BitmapData d = c.LockBits(new Rectangle(0,0,w,h), ImageLockMode.ReadWrite, PixelFormat.Format32bppArgb);
    int stride=d.Stride; byte[] px=new byte[stride*h]; System.Runtime.InteropServices.Marshal.Copy(d.Scan0,px,0,px.Length);
    for(int y=h-260;y<h;y++) for(int x=w-260;x<w;x++){ int i=y*stride+x*4; px[i]=0;px[i+1]=0;px[i+2]=0; }
    bool[] bg=new bool[w*h]; Stack<int> st=new Stack<int>();
    Action<int,int> seed=delegate(int x,int y){ int k=y*w+x; if(bg[k])return; int i=y*stride+x*4; int m=Math.Max(px[i],Math.Max(px[i+1],px[i+2])); if(m<=thr){bg[k]=true; st.Push(k);} };
    for(int x=0;x<w;x++){seed(x,0);seed(x,h-1);} for(int y=0;y<h;y++){seed(0,y);seed(w-1,y);}
    while(st.Count>0){ int k=st.Pop(); int x=k%w,y=k/w;
      if(x>0)seed(x-1,y); if(x<w-1)seed(x+1,y); if(y>0)seed(x,y-1); if(y<h-1)seed(x,y+1); }
    float[] a=new float[w*h]; for(int k=0;k<a.Length;k++) a[k]=bg[k]?0f:1f;
    float[] t=new float[w*h]; int R=2;
    for(int y=0;y<h;y++) for(int x=0;x<w;x++){ float s=0;int n=0; for(int dx=-R;dx<=R;dx++){int xx=x+dx; if(xx<0||xx>=w)continue; s+=a[y*w+xx];n++;} t[y*w+x]=s/n; }
    for(int y=0;y<h;y++) for(int x=0;x<w;x++){ float s=0;int n=0; for(int dy=-R;dy<=R;dy++){int yy=y+dy; if(yy<0||yy>=h)continue; s+=t[yy*w+x];n++;} a[y*w+x]=s/n; }
    int minX=w,minY=h,maxX=0,maxY=0;
    for(int y=0;y<h;y++) for(int x=0;x<w;x++){ int i=y*stride+x*4; float al=a[y*w+x]; px[i+3]=(byte)Math.Round(al*255);
      if(al>0.5f){ if(x<minX)minX=x; if(x>maxX)maxX=x; if(y<minY)minY=y; if(y>maxY)maxY=y; } }
    System.Runtime.InteropServices.Marshal.Copy(px,0,d.Scan0,px.Length); c.UnlockBits(d);
    int pad=6; Rectangle r=new Rectangle(Math.Max(0,minX-pad),Math.Max(0,minY-pad),Math.Min(w,maxX+pad)-Math.Max(0,minX-pad),Math.Min(h,maxY+pad)-Math.Max(0,minY-pad));
    Bitmap o=c.Clone(r,PixelFormat.Format32bppArgb); o.Save(dst,ImageFormat.Png); c.Dispose(); o.Dispose();
    return r.Width+"x"+r.Height;
  } }
